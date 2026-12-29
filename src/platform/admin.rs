//! The administration of players, campaigns, the token store and the worlds themselves. It
//! answers only to accounts with the administrator role.
use super::*;
use audit::About;
use auth::User;
use rooms::Room;
use rusqlite::types::ToSql;
use versalis::{
    camp::{BRANCHES, unit},
    catalog::{GOODS, good, known},
};

const DAY: i64 = 86400;
const DAYS: usize = 30;

fn number(db: &Connection, sql: &str, params: &[&dyn ToSql]) -> Result<i64> {
    Ok(db.prepare_cached(sql)?.query_row(params, |r| r.get(0))?)
}
/// One value for each of the last thirty days, the oldest first.
fn daily(db: &Connection, sql: &str, params: &[&dyn ToSql]) -> Result<Vec<i64>> {
    let mut days = vec![0; DAYS];
    let mut query = db.prepare_cached(sql)?;
    let mut rows = query.query(params)?;
    let today = now() / DAY;
    while let Some(row) = rows.next()? {
        let age = today - row.get::<_, i64>(0)?;
        if (0..DAYS as i64).contains(&age) {
            days[DAYS - 1 - age as usize] = row.get(1)?;
        }
    }
    Ok(days)
}
/// The currency of the newest sale. Every product has the same one, as far as anybody can add
/// them up.
fn currency(db: &Connection, cfg: &Config) -> Result<String> {
    let newest = "SELECT o.currency FROM orders o JOIN purchases p ON p.id=o.purchase_id WHERE p.mode=?1 ORDER BY p.created DESC LIMIT 1";
    let sold = db.query_row(newest, [cfg.wallet()], |r| r.get(0));
    Ok(sold.optional()?.unwrap_or_else(|| "eur".into()))
}
fn overview(db: &Connection, cfg: &Config) -> Result<Value> {
    let mode = cfg.wallet();
    let since = (now() / DAY - DAYS as i64 + 1) * DAY;
    let week = now() - 7 * DAY;
    let paid = "FROM ledger l JOIN purchases p ON p.id=l.purchase_id WHERE l.mode=?1 AND (SELECT COALESCE(SUM(amount),0) FROM adjustments WHERE purchase_id=p.id)=0";
    let count = |sql: &str| number(db, sql, &[]);
    Ok(json!({
        "players":count("SELECT COUNT(*) FROM accounts WHERE password_hash<>''")?,
        "joined":number(db,"SELECT COUNT(*) FROM accounts WHERE created>=?1 AND password_hash<>''",&[&week])?,
        "online":number(db,"SELECT COUNT(DISTINCT account_id) FROM seats WHERE seen_ms>?1",&[&(now_ms()-60_000)])?,
        "active":number(db,"SELECT COUNT(DISTINCT account_id) FROM seats WHERE seen_ms>?1",&[&(now_ms()-DAY*1000)])?,
        "games":count("SELECT COUNT(*) FROM campaigns WHERE archived=0 AND finished=0")?,
        "finished":count("SELECT COUNT(*) FROM campaigns WHERE finished=1 AND state<>''")?,
        "orders":number(db,&format!("SELECT COUNT(*) {paid}"),&[&mode])?,
        "cents":number(db,&format!("SELECT COALESCE(SUM(p.cents),0) {paid}"),&[&mode])?,
        "sold":number(db,&format!("SELECT COALESCE(SUM(p.coins),0) {paid}"),&[&mode])?,
        "spent":number(db,"SELECT COALESCE(-SUM(amount),0) FROM ledger WHERE amount<0 AND mode=?1",&[&mode])?,
        "held":number(db,"SELECT (SELECT COALESCE(SUM(amount),0) FROM ledger WHERE mode=?1)+(SELECT COALESCE(SUM(amount),0) FROM adjustments WHERE mode=?1)",&[&mode])?,
        "sales":daily(db,&format!("SELECT l.created/86400,SUM(p.cents) {paid} AND l.created>=?2 GROUP BY 1"),&[&mode,&since])?,
        "signups":daily(db,"SELECT created/86400,COUNT(*) FROM accounts WHERE created>=?1 GROUP BY 1",&[&since])?,
        "currency":currency(db,cfg)?,"today":now()/DAY,"log":audit::recent(db,About::default(),i64::MAX,8)?
    }))
}
const PAGE: usize = 50;
fn page(v: &Value) -> (String, usize) {
    let text = v["search"].as_str().unwrap_or("").trim().to_lowercase();
    let escaped = text
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    let page = v["page"].as_u64().unwrap_or(0).min(100_000) as usize;
    (format!("%{escaped}%"), page * PAGE)
}
fn users(db: &Connection, cfg: &Config, v: &Value) -> Result<Value> {
    let (like, skip) = page(v);
    let filter = match v["filter"].as_str() {
        Some("admins") => "AND d.account_id IS NOT NULL",
        Some("suspended") => "AND x.account_id IS NOT NULL",
        Some("buyers") => {
            "AND EXISTS(SELECT 1 FROM purchases p JOIN ledger l ON l.purchase_id=p.id WHERE p.account_id=a.id AND p.mode=?2)"
        }
        _ => "",
    };
    let from = format!(
        "FROM accounts a LEFT JOIN admins d ON d.account_id=a.id LEFT JOIN suspended_accounts x ON x.account_id=a.id
        WHERE a.password_hash<>'' AND (LOWER(a.name) LIKE ?1 ESCAPE '\\' OR a.email LIKE ?1 ESCAPE '\\') AND ?2=?2 {filter}"
    );
    let mode = cfg.wallet();
    let total = number(db, &format!("SELECT COUNT(*) {from}"), &[&like, &mode])?;
    let mut query = db.prepare(&format!(
        "SELECT a.id,a.name,a.email,a.created,x.account_id IS NOT NULL,d.account_id IS NOT NULL,
            (SELECT COUNT(*) FROM seats WHERE account_id=a.id),(SELECT MAX(seen_ms) FROM seats WHERE account_id=a.id),
            (SELECT COALESCE(SUM(amount),0) FROM ledger WHERE account_id=a.id AND mode=?2)
            +(SELECT COALESCE(SUM(amount),0) FROM adjustments WHERE account_id=a.id AND mode=?2)
        {from} ORDER BY a.created DESC,a.id LIMIT {PAGE} OFFSET ?3"
    ))?;
    let rows = query
        .query_map(params![like, mode, skip], |r| {
            Ok(json!({
                "id":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?,"email":r.get::<_,String>(2)?,
                "created":r.get::<_,i64>(3)?,"suspended":r.get::<_,bool>(4)?,"admin":r.get::<_,bool>(5)?,
                "games":r.get::<_,usize>(6)?,"seen":r.get::<_,Option<i64>>(7)?,"tokens":r.get::<_,i64>(8)?
            }))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!({"users":rows,"total":total,"size":PAGE}))
}
fn account(db: &Connection, cfg: &Config, id: &str) -> Result<Value> {
    let mut u = db
        .query_row(
            "SELECT a.id,name,email,created,recovery_hash IS NOT NULL,
                EXISTS(SELECT 1 FROM suspended_accounts WHERE account_id=a.id),EXISTS(SELECT 1 FROM admins WHERE account_id=a.id),
                (SELECT COUNT(*) FROM sessions WHERE account_id=a.id AND expires>?2),i.uid,COALESCE(i.verified,0),i.google IS NOT NULL
            FROM accounts a LEFT JOIN identities i ON i.account_id=a.id WHERE a.id=?1 AND password_hash<>''",
            params![id, now()],
            |r| {
                Ok(json!({
                    "id":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?,"email":r.get::<_,String>(2)?,
                    "created":r.get::<_,i64>(3)?,"recovery":r.get::<_,bool>(4)?,"suspended":r.get::<_,bool>(5)?,
                    "admin":r.get::<_,bool>(6)?,"sessions":r.get::<_,usize>(7)?,"uid":r.get::<_,Option<String>>(8)?,
                    "verified":r.get::<_,bool>(9)?,"google":r.get::<_,bool>(10)?
                }))
            },
        )
        .optional()?
        .ok_or_else(|| Error(404, t!("admin.account_no_longer_exists").into()))?;
    let mut query = db.prepare(
        "SELECT c.id,c.title,s.region,c.owner_id=s.account_id,c.game_minute,c.finished,c.archived,s.seen_ms
        FROM seats s JOIN campaigns c ON c.id=s.campaign_id WHERE s.account_id=?1 ORDER BY s.seen_ms DESC",
    )?;
    let games = query
        .query_map([id], |r| {
            Ok(json!({
                "id":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,"region":r.get::<_,usize>(2)?,
                "host":r.get::<_,bool>(3)?,"minute":r.get::<_,i64>(4)?,"finished":r.get::<_,bool>(5)?,
                "closed":r.get::<_,bool>(6)?,"seen":r.get::<_,i64>(7)?
            }))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let about = About {
        user: Some(id),
        ..Default::default()
    };
    u["firebase"] = json!(cfg.firebase.is_some());
    u["games"] = json!(games);
    u["wallet"] = billing::history(db, cfg, id)?;
    u["log"] = audit::recent(db, about, i64::MAX, 12)?;
    Ok(u)
}
fn games(db: &Connection, v: &Value) -> Result<Value> {
    let (like, skip) = page(v);
    let filter = match v["filter"].as_str() {
        Some("live") => "AND c.archived=0 AND c.finished=0",
        Some("finished") => "AND c.finished=1",
        Some("closed") => "AND c.archived=1",
        Some("public") => "AND g.campaign_id IS NOT NULL",
        Some("shared") => "AND (SELECT COUNT(*) FROM seats WHERE campaign_id=c.id)>1",
        _ => "",
    };
    let from = format!(
        "FROM campaigns c JOIN accounts a ON a.id=c.owner_id LEFT JOIN speeds p ON p.campaign_id=c.id
        LEFT JOIN public_games g ON g.campaign_id=c.id WHERE c.state<>'' AND (LOWER(c.title) LIKE ?1 ESCAPE '\\' OR LOWER(a.name) LIKE ?1 ESCAPE '\\') {filter}"
    );
    let total = number(db, &format!("SELECT COUNT(*) {from}"), &[&like])?;
    let mut query = db.prepare(&format!(
        "SELECT c.id,c.title,a.id,a.name,c.game_minute,c.finished,c.archived,COALESCE(p.rate,60),c.invite IS NOT NULL,
            (SELECT COUNT(*) FROM seats WHERE campaign_id=c.id),(SELECT MAX(seen_ms) FROM seats WHERE campaign_id=c.id),
            g.campaign_id IS NOT NULL,g.places,c.tick_ms
        {from} ORDER BY 11 DESC,c.updated DESC,c.id LIMIT {PAGE} OFFSET ?2"
    ))?;
    let time = now_ms();
    let live = games::featured(db)?;
    let rows = query
        .query_map(params![like, skip], |r| {
            let over = r.get::<_, bool>(5)? || r.get::<_, bool>(6)?;
            let rate = if over { 0 } else { r.get(7)? };
            let minute = games::today(r.get(4)?, r.get(13)?, rate, time);
            let id: String = r.get(0)?;
            Ok(json!({
                "live":live.as_ref()==Some(&id),"id":id,"title":r.get::<_,String>(1)?,"owner":r.get::<_,String>(2)?,
                "host":r.get::<_,String>(3)?,"minute":minute,"finished":r.get::<_,bool>(5)?,
                "closed":r.get::<_,bool>(6)?,"pace":rooms::pace(r.get(7)?),"open":r.get::<_,bool>(8)?,
                "players":r.get::<_,usize>(9)?,"seen":r.get::<_,Option<i64>>(10)?,
                "public":r.get::<_,bool>(11)?,"places":r.get::<_,Option<usize>>(12)?
            }))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!({"games":rows,"total":total,"size":PAGE}))
}
/// The whole world of a campaign, with every value the editor can change.
fn world(db: &Connection, w: &World, room: &Room) -> Result<Value> {
    let g = &room.game;
    let board = g.victory_board(w);
    let regions: Vec<_> = (0..20)
        .map(|r| {
            json!({
                "name":REGIONS[r],"holdings":g.holdings(r),"income":g.income(r),"score":g.score(r),
                "land":board.regions[r].land,"troops":g.garrisons(r),
                "level":g.network.regions[r].level(),
                "capital":g.active_region(r).then(||g.capital(r))
            })
        })
        .collect();
    let provinces: Vec<_> = w
        .places
        .iter()
        .enumerate()
        .map(|(i, p)| {
            json!({"name":p.city(),"code":p.code,"home":p.region,"harbor":p.harbor.is_some(),"estate":g.estate(w,i)})
        })
        .collect();
    let about = About {
        game: Some(&room.id),
        ..Default::default()
    };
    Ok(json!({
        "id":room.id,"title":room.title,"owner":room.owner,"invite":room.invite,"closed":room.closed,
        "finished":g.victory.finished(),"result":g.victory.result.as_ref().map(|c|c.summary()),
        "minute":g.date(g.now),"weather":g.report.is_some(),"pace":rooms::pace(room.rate),"rules":g.rules,
        "population":g.scale.population_limit(),"focus":g.victory.focus,"deadline":g.date(g.victory.deadline),
        "live":games::featured(db)?.as_ref()==Some(&room.id),"listing":room.listing.as_ref().map(|l|json!({"about":l.about,"places":l.places,"boosts":l.boosts,"joining":l.joining})),
        "players":room.players(db)?,"free":room.free(db)?,"regions":regions,"provinces":provinces,
        "events":g.log.iter().take(20).map(|e|json!({"at":g.date(e.at),"text":e.message,"icon":e.icon})).collect::<Vec<_>>(),
        "log":audit::recent(db,about,i64::MAX,12)?
    }))
}
/// Names and limits of what the editor offers.
fn choices() -> Value {
    let kinds: Vec<_> = versalis::camp::KINDS
        .iter()
        .map(|k| json!({"id":k,"name":k.name()}))
        .collect();
    let research: Vec<_> = versalis::catalog::TREE
        .iter()
        .map(|t| json!({"id":t.id,"name":known(&t.name),"requires":t.requires,"level":t.level}))
        .collect();
    let goals: Vec<_> = versalis::victory::PATHS
        .iter()
        .map(|p| json!({"id":p,"name":p.title()}))
        .collect();
    let goods: Vec<_> = (0..GOODS).map(good).collect();
    let units: Vec<_> = (0..BRANCHES).map(unit).collect();
    json!({
        "goods":goods,"units":units,"kinds":kinds,"research":research,
        "goals":goals,"paces":rooms::paces(),"setup":Setup::default()
    })
}
/// A game that every player can join. It starts without players: the computer runs a region
/// until somebody takes it.
fn publish(db: &mut Connection, w: &World, actor: &User, v: &Value) -> Result<Value> {
    let title = rooms::title(v)?;
    let listing = rooms::Listing::read(v)?;
    let rate = rooms::rate(v, true)?;
    let setup: Setup = serde_json::from_value(v["setup"].clone())
        .map_err(|_| Error::invalid(t!("admin.fill_every_field_valid")))?;
    let mut g = Game::with(w, 0, &setup).map_err(Error::invalid)?;
    g.report = rooms::real_weather(v, rate)?;
    let tx = transaction(db)?;
    let id = games::found(&tx, &actor.id, title, None, g, rate)?;
    listing.save(&tx, &id)?;
    let about = About {
        game: Some(&id),
        ..Default::default()
    };
    audit::note(
        &tx,
        &actor.name,
        about,
        "publish",
        t!("admin.opened_public_game"),
    )?;
    if v["live"] == true {
        let detail = Room::load(&tx, w, &id)?.feature(&tx, true)?;
        audit::note(&tx, &actor.name, about, "live", &detail)?;
    }
    tx.commit()?;
    Ok(json!({"id":id}))
}
/// How the accounts of Firebase and the store of Stripe are doing, without any key.
fn services(db: &Connection, cfg: &Config) -> Result<Value> {
    let firebase = match &cfg.firebase {
        Some(fb) => {
            let (waiting, tries) = mirror::waiting(db)?;
            let about = fb.known();
            let nameless = "SELECT 1 FROM admins d JOIN accounts a ON a.id=d.account_id WHERE a.email NOT LIKE '%@%'";
            json!({
                "project":fb.project,"connected":about.is_some(),"waiting":waiting,"stuck":tries>5,
                "google":about.is_some_and(|a|a.google.is_some()),
                "landing":google::unknown().then(||google::landing(cfg)),"nameless":exists(db,nameless,[])?
            })
        }
        None => Value::Null,
    };
    let stripe = if cfg.stripe() {
        let shelf = shop::shelf();
        json!({"mode":cfg.mode,"at":shelf.at,"odd":shelf.odd,"offers":shelf.offers.len(),
            "webhook":shop::signature(db,cfg)?.is_some()})
    } else {
        Value::Null
    };
    Ok(json!({"firebase":firebase,"stripe":stripe}))
}
/// The state of the server itself, for the page that looks after it.
fn server(db: &Connection, cfg: &Config) -> Result<Value> {
    let copies: Vec<_> = backup::list(cfg)
        .into_iter()
        .map(|(name, bytes, at)| json!({"name":name,"bytes":bytes,"at":at}))
        .collect();
    let path = std::path::absolute(&cfg.db).unwrap_or_else(|_| cfg.db.clone());
    Ok(json!({
        "services":services(db,cfg)?,"weather":weather::newest(),"weather_contact":settings::contact(db)?,
        "database":path.display().to_string(),"copies":copies,"address":cfg.base,"version":crate::VERSION,
        "bytes":std::fs::metadata(&cfg.db).map_or(0,|f|f.len()),"secure":cfg.public.is_some()
    }))
}
fn user(db: &Connection, id: &str) -> Result<User> {
    db.query_row(
        "SELECT a.id,name,email,created,COALESCE(i.verified,0) FROM accounts a LEFT JOIN identities i ON i.account_id=a.id
        WHERE a.id=?1 AND password_hash<>''",
        [id],
        |r| {
            Ok(User {
                id: r.get(0)?,
                name: r.get(1)?,
                email: r.get(2)?,
                created: r.get(3)?,
                recovery: false,
                admin: false,
                verified: r.get(4)?,
                password: true,
                google: false,
                fresh: false,
            })
        },
    )
    .optional()?
    .ok_or_else(|| Error(404, t!("admin.account_no_longer_exists").into()))
}

/// An address that is taken, in words for an administrator.
fn used(e: Error) -> Error {
    match e.0 {
        409 => Error::invalid(t!("admin.email_already_registered")),
        _ => e,
    }
}
pub(super) fn manage(
    db: &mut Connection,
    w: &World,
    cfg: &Config,
    actor: &User,
    v: &Value,
    language: &str,
) -> Result<Value> {
    let op = field(v, "op")?;
    match op {
        "overview" => return overview(db, cfg),
        "users" => return users(db, cfg, v),
        "user" => return account(db, cfg, field(v, "user")?),
        "games" => return games(db, v),
        "choices" => return Ok(choices()),
        "publish" => return publish(db, w, actor, v),
        "server" => return server(db, cfg),
        "backup" => {
            backup::now(db, cfg, "")?;
            audit::note(
                db,
                &actor.name,
                About::default(),
                op,
                t!("admin.saved_copy_database"),
            )?;
            return server(db, cfg);
        }
        "log" => {
            let before = v["before"].as_i64().unwrap_or(i64::MAX);
            return audit::recent(db, About::default(), before, 60);
        }
        "settings" => {
            let mut s = settings::public(db, cfg)?;
            (s["mode"], s["public"]) = (json!(cfg.mode), json!(cfg.public.is_some()));
            if cfg.stripe() {
                let shelf = shop::fresh(cfg, 5);
                s["packs"] = json!(shelf.offers);
                s["odd"] = json!(shelf.odd);
            }
            return Ok(s);
        }
        "game" => {
            let tx = transaction(db)?;
            let room = Room::open(&tx, w, field(v, "id")?)?;
            room.save(&tx)?;
            let view = world(&tx, w, &room)?;
            tx.commit()?;
            return Ok(view);
        }
        "register" => {
            let id = auth::register(db, cfg, v, language).map_err(used)?;
            let name = auth::name(v)?;
            let about = About {
                user: Some(&id),
                ..Default::default()
            };
            audit::note(
                db,
                &actor.name,
                about,
                op,
                &t!("admin.created_account", name),
            )?;
            return Ok(json!({"user":id}));
        }
        "save-settings" => {
            let tx = transaction(db)?;
            let changed = settings::change(&tx, cfg, v)?;
            audit::note(
                &tx,
                &actor.name,
                About::default(),
                "settings",
                &t!("admin.saved", changed),
            )?;
            tx.commit()?;
            return Ok(json!({}));
        }
        "refund" => {
            let id = field(v, "purchase")?;
            let coins = billing::refund(db, cfg, id)?;
            let owner: String =
                db.query_row("SELECT account_id FROM purchases WHERE id=?1", [id], |r| {
                    r.get(0)
                })?;
            let about = About {
                user: Some(&owner),
                ..Default::default()
            };
            audit::note(
                db,
                &actor.name,
                about,
                op,
                &t!("admin.refunded_purchase_tokens", coins),
            )?;
            return Ok(json!({}));
        }
        _ => (),
    }
    if let Some(done) = campaign(db, w, actor, op, v)? {
        return Ok(done);
    }
    if op == "profile" {
        let u = user(db, field(v, "user")?)?;
        auth::profile(db, cfg, (&u.id, &u.email, &u.name), v, language).map_err(used)?;
        let about = About {
            user: Some(&u.id),
            ..Default::default()
        };
        audit::note(db, &actor.name, about, op, t!("admin.changed_profile"))?;
        return Ok(json!({}));
    }
    people(db, w, cfg, actor, op, v)
}
/// Changes to one campaign. None when the operation concerns an account.
fn campaign(
    db: &mut Connection,
    w: &World,
    actor: &User,
    op: &str,
    v: &Value,
) -> Result<Option<Value>> {
    if !matches!(
        op,
        "rename"
            | "invite"
            | "revoke"
            | "pace"
            | "close"
            | "reopen"
            | "assign"
            | "remove"
            | "transfer"
            | "skip"
            | "rules"
            | "continue"
            | "world"
            | "listing"
            | "live"
            | "weather"
            | "discard"
    ) {
        return Ok(None);
    }
    let tx = transaction(db)?;
    let mut room = Room::open(&tx, w, field(v, "id")?)?;
    let member = v["user"].as_str();
    let who = || member.ok_or_else(|| Error::invalid(t!("admin.choose_player")));
    let command = |room: &mut Room, cmd: Command| room.game.apply(w, cmd).map_err(Error::invalid);
    let detail = match op {
        "rename" => room.rename(&tx, v)?,
        "invite" => room.invite(&tx, true)?,
        "revoke" => room.invite(&tx, false)?,
        "pace" => room.set_pace(&tx, rooms::rate(v, true)?, t!("admin.set_by_administrator"))?,
        "listing" => room.relist(&tx, v)?,
        "live" => room.feature(&tx, v["on"] == true)?,
        "weather" => room.set_weather(v)?,
        "close" => room.close(&tx, true)?,
        "reopen" => room.close(&tx, false)?,
        "assign" => room.assign(&tx, &user(&tx, who()?)?, games::region(v)?)?,
        "remove" => room.remove(&tx, who()?)?,
        "transfer" => room.transfer(&tx, who()?)?,
        "skip" if room.rate == games::REAL => {
            return Err(Error::invalid(t!("admin.real_time_cannot_skip")));
        }
        "skip" => {
            let hours = v["hours"]
                .as_i64()
                .filter(|h| (1..=720).contains(h))
                .ok_or_else(|| Error::invalid(t!("admin.skip_between_1_hour")))?;
            command(&mut room, Command::Advance(hours * 60))?;
            t!("admin.skipped_hours", hours)
        }
        "rules" => {
            let rules = serde_json::from_value(v["rules"].clone())
                .map_err(|_| Error::invalid(t!("admin.fill_every_rule")))?;
            command(&mut room, Command::Configure(rules))?;
            t!("admin.changed_rules").into()
        }
        "continue" => {
            command(&mut room, Command::FreePlay)?;
            // The time since the result does not count.
            room.resume();
            t!("admin.continued_free_play").into()
        }
        "world" => {
            let order: versalis::steward::Order = serde_json::from_value(v["order"].clone())
                .map_err(|_| Error::invalid(t!("admin.fill_every_field_valid")))?;
            use versalis::steward::Order;
            let list = |regions: &[usize]| {
                if regions.len() == 20 {
                    return t!("admin.everyone").to_owned();
                }
                let names: Vec<_> = regions
                    .iter()
                    .filter_map(|&r| REGIONS.get(r))
                    .copied()
                    .collect();
                names.join(", ")
            };
            let text = match &order {
                Order::Region(r, _) => t!("admin.edited", list(&[*r])),
                Order::Province(i, _) => t!(
                    "admin.edited",
                    w.places.get(*i).map_or(t!("admin.province"), |p| p.city())
                ),
                Order::Gift(regions, _) => t!("admin.sent_gift", list(regions)),
                Order::Notice(regions, text) => t!("admin.told", list(regions), text),
            };
            command(&mut room, Command::Steward(order))?;
            text
        }
        _ => {
            let (id, title) = (room.id.clone(), room.title.clone());
            room.discard(&tx)?;
            let about = About {
                game: Some(&id),
                ..Default::default()
            };
            audit::note(&tx, &actor.name, about, op, &t!("admin.deleted", title))?;
            tx.commit()?;
            return Ok(Some(json!({})));
        }
    };
    room.save(&tx)?;
    let about = About {
        user: member,
        game: Some(&room.id),
    };
    audit::note(&tx, &actor.name, about, op, &detail)?;
    let invite = room.invite.clone();
    tx.commit()?;
    Ok(Some(json!({"invite":invite})))
}
/// Changes to one account.
fn people(
    db: &mut Connection,
    w: &World,
    cfg: &Config,
    actor: &User,
    op: &str,
    v: &Value,
) -> Result<Value> {
    let u = user(db, field(v, "user")?)?;
    let uid = u.id.as_str();
    let about = About {
        user: Some(uid),
        ..Default::default()
    };
    if op == "create" {
        let game = games::create(db, w, &u, v)?;
        let about = About {
            game: game["id"].as_str(),
            ..about
        };
        audit::note(db, &actor.name, about, op, t!("admin.created_game"))?;
        return Ok(game);
    }
    if matches!(op, "suspend" | "demote" | "erase") && actor.id == uid {
        return Err(Error::invalid(t!("admin.another_administrator_has_do")));
    }
    let tx = transaction(db)?;
    let mut result = json!({});
    let detail = match op {
        "resume" => {
            tx.execute("DELETE FROM suspended_accounts WHERE account_id=?1", [uid])?;
            t!("admin.allowed_sign_again").into()
        }
        "suspend" | "logout" | "recovery" => {
            tx.execute("DELETE FROM sessions WHERE account_id=?1", [uid])?;
            if op == "suspend" {
                tx.execute(
                    "INSERT INTO suspended_accounts(account_id) VALUES (?1) ON CONFLICT DO NOTHING",
                    [uid],
                )?;
                t!("admin.suspended_account").into()
            } else if op == "recovery" {
                let code = crypto::random();
                tx.execute(
                    "UPDATE accounts SET recovery_hash=?1 WHERE id=?2",
                    params![crypto::digest(&code), uid],
                )?;
                result = json!({"code":code});
                t!("admin.issued_recovery_code").into()
            } else {
                t!("admin.signed_out_every_device").to_owned()
            }
        }
        "promote" => {
            tx.execute(
                "INSERT INTO admins(account_id,created) VALUES (?1,?2) ON CONFLICT DO NOTHING",
                params![uid, now()],
            )?;
            mirror::touch(&tx, "admin", uid, "")?;
            t!("admin.made_administrator").into()
        }
        "demote" => {
            tx.execute("DELETE FROM admins WHERE account_id=?1", [uid])?;
            mirror::touch(&tx, "admin", uid, "")?;
            t!("admin.no_longer_administrator").into()
        }
        "tokens" => {
            let amount = v["amount"]
                .as_i64()
                .ok_or_else(|| Error::invalid(t!("admin.enter_number_tokens")))?;
            let reason = v["reason"].as_str().unwrap_or("");
            billing::adjust(&tx, cfg, uid, amount, reason)?;
            let what = if amount > 0 {
                t!("admin.gave", amount)
            } else {
                t!("admin.took", -amount)
            };
            let why = if reason.is_empty() { "" } else { " · " };
            what + why + reason
        }
        "erase" => {
            auth::erase(&tx, w, uid)?;
            t!("admin.deleted_account").into()
        }
        _ => return Err(Error::invalid(t!("admin.unknown_admin_operation"))),
    };
    audit::note(&tx, &actor.name, about, op, detail.trim())?;
    tx.commit()?;
    Ok(result)
}
/// The account that a person at the command line of the server means.
fn named(db: &Connection, who: &str) -> Result<String> {
    db.query_row(
        "SELECT id FROM accounts WHERE password_hash<>'' AND
        (email=?1 OR id=(SELECT account_id FROM user_names WHERE name=?1))",
        [who.trim().to_ascii_lowercase()],
        |r| r.get(0),
    )
    .optional()?
    .ok_or_else(|| Error::invalid(format!("There is no account named {who}.")))
}
/// Give the role to an account that exists, from the command line of the server.
pub(super) fn appoint(db: &Connection, who: &str) -> Result<()> {
    let id = named(db, who)?;
    db.execute(
        "INSERT INTO admins(account_id,created) VALUES (?1,?2) ON CONFLICT DO NOTHING",
        params![id, now()],
    )?;
    mirror::touch(db, "admin", &id, "")?;
    console(db, &id, "promote", t!("admin.made_administrator"))
}
/// Give an account a new password from the command line of the server.
pub(super) fn set_password(db: &Connection, cfg: &Config, who: &str, new: &str) -> Result<()> {
    let id = named(db, who)?;
    auth::reset(db, &id, &members::password(db, cfg, &id, new)?)?;
    console(db, &id, "password", t!("admin.set_new_password"))
}
fn console(db: &Connection, id: &str, action: &str, detail: &str) -> Result<()> {
    let about = About {
        user: Some(id),
        ..Default::default()
    };
    audit::note(db, t!("admin.server_console"), about, action, detail)
}

pub(super) const FIRST: &str = "admin";
/// Create the first administrator on a database that has none. An account that is there
/// already keeps its password.
pub(super) fn found(db: &Connection) -> Result<()> {
    if exists(db, "SELECT 1 FROM admins", [])? {
        return Ok(());
    }
    if named(db, FIRST).is_ok() {
        return appoint(db, FIRST);
    }
    let (id, hash) = (crypto::random(), crypto::hash(FIRST));
    db.execute(
        "INSERT INTO accounts(id,email,name,password_hash,created) VALUES (?1,?2,?2,?3,?4)",
        params![id, FIRST, hash, now()],
    )?;
    // The warning about the first password lasts for as long as somebody still has this hash.
    db.execute(
        "INSERT INTO settings(name,value) VALUES ('first_password',?1) ON CONFLICT(name) DO UPDATE SET value=excluded.value",
        [json!(hash).to_string()],
    )?;
    appoint(db, FIRST)
}
/// Whether the first administrator still has the password that everybody can read in the guide.
pub(super) fn untouched(db: &Connection) -> Result<bool> {
    Ok(exists(
        db,
        "SELECT 1 FROM settings s JOIN accounts a ON s.value='\"'||a.password_hash||'\"' WHERE s.name='first_password'",
        [],
    )?)
}
