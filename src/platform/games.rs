use super::*;
use auth::User;

pub(super) fn list(db: &mut Connection, w: &World, u: &User) -> Result<Value> {
    refresh(db, w, Some(&u.id))?;
    let mut query=db.prepare("SELECT c.id,c.title,c.owner_id=s.account_id,c.invite,c.game_minute,c.updated,(c.archived=1 OR h.account_id IS NOT NULL),c.finished,s.region,
        (SELECT COUNT(*) FROM seats WHERE campaign_id=c.id),c.archived,COALESCE(p.rate,60),
        (SELECT COUNT(*) FROM seats WHERE campaign_id=c.id AND seen_ms>?2 AND account_id<>?1),c.state,EXISTS(SELECT 1 FROM public_games WHERE campaign_id=c.id) FROM campaigns c JOIN seats s ON s.campaign_id=c.id
        LEFT JOIN hidden_games h ON h.campaign_id=c.id AND h.account_id=s.account_id LEFT JOIN speeds p ON p.campaign_id=c.id
        WHERE s.account_id=?1 ORDER BY 7,s.seen_ms DESC,c.updated DESC,c.id")?;
    let mut rows=query.query_map(params![u.id,now_ms()-6000],|r|{
        let public=r.get::<_,bool>(14)?;
        let owner=r.get::<_,bool>(2)?&&!public;
        Ok((r.get::<_,String>(13)?,json!({"id":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,"owner":owner,"public":public,
            "invite":if owner {r.get::<_,Option<String>>(3)?}else{None},
            "minute":r.get::<_,i64>(4)?,"updated":r.get::<_,i64>(5)?,"archived":r.get::<_,bool>(6)?,
            "finished":r.get::<_,bool>(7)?,"region":r.get::<_,usize>(8)?,"players":r.get::<_,usize>(9)?,"closed":r.get::<_,bool>(10)?,
            "pace":rooms::pace(r.get(11)?),"online":r.get::<_,usize>(12)?})))
    })?.collect::<rusqlite::Result<Vec<_>>>()?;
    // The cards on the dashboard show the borders and the rank of each game in play.
    for (state, card) in rows.iter_mut().filter(|(_, c)| c["archived"] == false) {
        let g = decode(state, w)?;
        let r = card["region"].as_u64().unwrap() as usize;
        card["owners"] = json!(g.provinces.iter().map(|p| p.owner).collect::<Vec<_>>());
        card["land"] = json!(g.provinces.iter().filter(|p| p.owner == r).count());
        card["rank"] = json!(g.ranking().iter().position(|&x| x == r).map(|k| k + 1));
        card["won"] = json!(g.victory.result.as_ref().map(|c| c.won(r)));
    }
    Ok(json!(rows.into_iter().map(|(_, c)| c).collect::<Vec<_>>()))
}
pub(super) fn region(v: &Value) -> Result<usize> {
    v["region"]
        .as_u64()
        .filter(|&r| r < 20)
        .map(|r| r as usize)
        .ok_or_else(|| Error::invalid(t!("games.choose_region")))
}
pub(super) fn state(g: &Game) -> Result<String> {
    serde_json::to_string(g).map_err(|_| Error::internal())
}
pub(super) fn decode(s: &str, w: &World) -> Result<Game> {
    let mut g: Game = serde_json::from_str(s).map_err(|_| Error::internal())?;
    if g.version != versalis::game::SAVE_VERSION {
        g.migrate(w).map_err(|_| Error::internal())?;
    }
    // Numbers given to orders are not a new save version.
    g.number_orders();
    g.settle_climate(versalis::weather::OLD_CLIMATE);
    g.settle_cipher(crypto::seed());
    g.close_stalls();
    Ok(g)
}
pub(super) fn seat(db: &Connection, id: &str, u: &User, r: usize) -> Result<()> {
    db.execute(
        "INSERT INTO seats (campaign_id,account_id,region,seen_ms) VALUES (?1,?2,?3,?4)",
        params![id, u.id, r, now_ms()],
    )?;
    Ok(())
}
/// Players start private games only: alone, or with friends who have the invite. The clock runs
/// at the normal pace or in real time.
pub(super) fn create(db: &mut Connection, w: &World, u: &User, v: &Value) -> Result<Value> {
    let r = region(v)?;
    let title = rooms::title(v)?;
    let invite = (v["shared"] == true).then(rooms::code);
    let rate = if v["real"] == true { REAL } else { 60 };
    let setup = Setup {
        peace: v["peace"].as_i64().unwrap_or(PEACE_DAYS),
        ..Default::default()
    };
    let mut g = Game::with(w, r, &setup).map_err(Error::invalid)?;
    g.report = rooms::real_weather(v, rate)?;
    g.seat(r, &u.name, true).map_err(Error::invalid)?;
    let tx = transaction(db)?;
    let id = found(&tx, &u.id, title, invite, g, rate)?;
    seat(&tx, &id, u, r)?;
    tx.commit()?;
    Ok(json!({"id":id}))
}
/// Save a new campaign and start its clock, on the date and the time that Italy has now.
pub(super) fn found(
    db: &Connection,
    owner: &str,
    title: &str,
    invite: Option<String>,
    mut g: Game,
    rate: i64,
) -> Result<String> {
    let id = crypto::random();
    let time = now_ms();
    g.settle_climate(time as u64);
    g.settle_cipher(crypto::seed());
    g.begin(italian(time));
    g.speed = speed(rate);
    weather::follow(&mut g);
    db.execute("INSERT INTO campaigns(id,owner_id,title,invite,state,game_minute,updated,tick_ms) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
        params![id,owner,title,invite,state(&g)?,g.date(g.now),now(),time])?;
    if rate != 60 {
        db.execute(
            "INSERT INTO speeds(campaign_id,rate) VALUES (?1,?2)",
            params![id, rate],
        )?;
    }
    Ok(id)
}
/// The date in a running campaign for a list, which does not load the worlds.
pub(super) fn today(minute: i64, clock: i64, rate: i64, time: i64) -> i64 {
    let since = if clock == 0 { 0 } else { time - clock };
    minute + since.max(0) * rate / 60_000
}
/// The public game that the administrators chose for the home page, while it is running.
pub(super) fn featured(db: &Connection) -> Result<Option<String>> {
    let Some(id) = settings::read::<String>(db, "live")? else {
        return Ok(None);
    };
    let running = "SELECT 1 FROM public_games g JOIN campaigns c ON c.id=g.campaign_id WHERE c.id=?1 AND c.archived=0 AND c.finished=0";
    Ok(exists(db, running, [&id])?.then_some(id))
}
/// The live game for everybody who opens the home page, with or without an account: the regions
/// that are free, and the one this account has in it. Null when there is no live game.
pub(super) fn live(db: &Connection, w: &World, u: Option<&User>) -> Result<Value> {
    let account = u.map_or("", |u| &u.id);
    let Some(id) = featured(db)? else {
        return Ok(Value::Null);
    };
    let Some(mut card) = listed(db, account, Some(&id))?.pop() else {
        return Ok(Value::Null);
    };
    // Visitors do not move the clock. Whoever takes a region does.
    let room = rooms::Room::load(db, w, &id)?;
    card["free"] = json!(room.vacant(db)?);
    card["region"] = json!(room.region(db, account)?);
    Ok(card)
}
/// The public games that are running, for players who look for one to join. The live one comes
/// first and those without room last.
pub(super) fn public(db: &Connection, u: &User) -> Result<Value> {
    let live = featured(db)?;
    let mut games = listed(db, &u.id, None)?;
    for g in &mut games {
        g["live"] = json!(live.as_deref() == g["id"].as_str());
    }
    games.sort_by_key(|g| (g["live"] != true, g["open"] != true));
    Ok(json!(games))
}
/// What the pages show about running public games: all of them, or the one with this id.
fn listed(db: &Connection, account: &str, only: Option<&str>) -> Result<Vec<Value>> {
    let mut query = db.prepare(
        "SELECT c.id,c.title,g.about,g.places,g.boosts,g.joining,c.game_minute,c.tick_ms,COALESCE(p.rate,60),
            (SELECT COUNT(*) FROM seats WHERE campaign_id=c.id),
            EXISTS(SELECT 1 FROM seats WHERE campaign_id=c.id AND account_id=?1),json_type(c.state,'$.report') IS NOT NULL,
            (SELECT json_group_array(json_extract(value,'$.owner')) FROM json_each(c.state,'$.provinces'))
        FROM public_games g JOIN campaigns c ON c.id=g.campaign_id LEFT JOIN speeds p ON p.campaign_id=c.id
        WHERE c.archived=0 AND c.finished=0 AND (?2 IS NULL OR c.id=?2) ORDER BY c.updated DESC,c.id LIMIT 60",
    )?;
    let time = now_ms();
    let rows = query
        .query_map(params![account, only], |r| {
            let (minute, clock, rate): (i64, i64, i64) = (r.get(6)?, r.get(7)?, r.get(8)?);
            let (places, players): (usize, usize) = (r.get(3)?, r.get(9)?);
            let owners: Vec<usize> =
                serde_json::from_str(&r.get::<_, String>(12)?).unwrap_or_default();
            Ok(json!({
                "id":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,"about":r.get::<_,String>(2)?,
                "places":places,"boosts":r.get::<_,bool>(4)?,"minute":today(minute,clock,rate,time),"pace":rooms::pace(rate),
                "players":players,"open":r.get::<_,bool>(5)? && players<places,"joined":r.get::<_,bool>(10)?,
                "weather":r.get::<_,bool>(11)?,"owners":owners
            }))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}
pub(super) fn join(
    db: &mut Connection,
    w: &World,
    u: &User,
    v: &Value,
    claim: bool,
) -> Result<Value> {
    // A private game opens with its invite, a public one with its own address.
    let (by, key) = if v["game"].is_string() {
        (
            "id=?1 AND id IN (SELECT campaign_id FROM public_games)",
            field(v, "game")?.to_owned(),
        )
    } else {
        ("invite=?1", field(v, "invite")?.trim().to_lowercase())
    };
    let tx = transaction(db)?;
    let id: String = tx
        .query_row(
            &format!("SELECT id FROM campaigns WHERE {by} AND archived=0 AND finished=0"),
            [key],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| Error(404, t!("games.invite_invalid_or_campaign").into()))?;
    if exists(
        &tx,
        "SELECT 1 FROM seats WHERE campaign_id=?1 AND account_id=?2",
        params![id, u.id],
    )? {
        return Err(Error(409, t!("games.campaign_already_dashboard").into()));
    }
    let mut room = rooms::Room::open(&tx, w, &id)?;
    room.save(&tx)?;
    if room.game.victory.finished() {
        tx.commit()?;
        return Err(Error::invalid(t!("games.campaign_ended")));
    }
    let free = room.vacant(&tx)?;
    if !claim {
        let players = room.players(&tx)?.len();
        tx.commit()?;
        return Ok(json!({"title":room.title,"free":free,"players":players,
            "about":room.listing.as_ref().map(|l|&l.about),"pace":rooms::pace(room.rate),
            "minute":room.game.date(room.game.now),"weather":room.game.report.is_some(),"owners":room.game.provinces.iter().map(|p|p.owner).collect::<Vec<_>>()}));
    }
    let r = region(v)?;
    if !free.contains(&r) {
        let why = if free.is_empty() {
            t!("games.game_takes_no_more")
        } else {
            t!("games.seat_taken_choose_another")
        };
        return Err(Error(409, why.into()));
    }
    room.assign(&tx, u, r)?;
    room.save(&tx)?;
    tx.commit()?;
    Ok(json!({"id":id}))
}
pub(super) fn archive(db: &Connection, u: &User, v: &Value) -> Result<Value> {
    let archived = v["archived"]
        .as_bool()
        .ok_or_else(|| Error::invalid(t!("games.missing_archive_choice")))?;

    let id = field(v, "id")?;
    if !exists(
        db,
        "SELECT 1 FROM seats WHERE campaign_id=?1 AND account_id=?2",
        params![id, u.id],
    )? {
        return Err(Error::denied());
    }
    db.execute(
        if archived {
            "INSERT INTO hidden_games(campaign_id,account_id) VALUES (?1,?2) ON CONFLICT DO NOTHING"
        } else {
            "DELETE FROM hidden_games WHERE campaign_id=?1 AND account_id=?2"
        },
        params![id, u.id],
    )?;
    Ok(json!({}))
}

/// The pace of a campaign in real time: a minute of the campaign takes a minute.
pub(super) const REAL: i64 = 1;
/// The speed that the page of a game shows. It knows no speed below the normal one.
pub(super) fn speed(rate: i64) -> u32 {
    if rate == 0 {
        0
    } else {
        (rate / 60).max(1) as u32
    }
}
// `rate` is in simulated minutes per real minute, sixty at the normal pace. Retain the
// fraction across polls, server restarts and offline periods. Each simulation processes
// all events. A paused campaign does not catch up afterwards. A campaign in real time shows
// what the clocks of Italy show, so it skips an hour in spring and waits for one in autumn.
pub(super) fn advance(g: &mut Game, w: &World, clock: &mut i64, time: i64, rate: i64) {
    if *clock == 0 || rate == 0 {
        *clock = time;
    }
    weather::follow(g);
    let start = g.now;
    if rate == REAL && !g.victory.finished() {
        // Campaigns from before the Italian calendar take it over where they are.
        if g.epoch == 0 {
            g.resume(italian(*clock))
        }
        g.tick(w, italian(time) - g.date(g.now));
        *clock = time - time.rem_euclid(60_000);
    } else if rate > 0 && !g.victory.finished() {
        // Every rate a campaign can have divides a minute into whole milliseconds.
        let step = 60_000 / rate;
        let dt = time.saturating_sub(*clock).max(0) / step;
        if dt > 0 {
            g.tick(w, dt);
            *clock += dt * step;
        }
    }
    if g.now != start {
        weather::follow(g)
    }
    g.speed = if g.victory.finished() { 0 } else { speed(rate) };
}
pub(super) fn save(db: &Connection, id: &str, g: &Game, clock: i64) -> Result<()> {
    db.execute("UPDATE campaigns SET state=?1,game_minute=?2,tick_ms=?3,updated=?4,finished=?5 WHERE id=?6",
        params![state(g)?,g.date(g.now),clock,now(),g.victory.finished(),id])?;
    Ok(())
}
pub(super) fn refresh(db: &mut Connection, w: &World, user: Option<&str>) -> Result<()> {
    let tx = transaction(db)?;
    {
        let mut q=tx.prepare("SELECT id,state,tick_ms,COALESCE(p.rate,60) FROM campaigns LEFT JOIN speeds p ON p.campaign_id=id WHERE archived=0 AND finished=0 AND tick_ms<=?1 AND (?2 IS NULL OR id IN (SELECT campaign_id FROM seats WHERE account_id=?2))")?;
        let time = now_ms();
        let mut rows = q.query(params![time - 1000, user])?;
        while let Some(row) = rows.next()? {
            let mut g = decode(&row.get::<_, String>(1)?, w)?;
            let mut clock = row.get(2)?;
            let before = g.now;
            advance(&mut g, w, &mut clock, time, row.get(3)?);
            if g.now != before {
                save(&tx, &row.get::<_, String>(0)?, &g, clock)?;
            }
        }
    }
    tx.commit()?;
    Ok(())
}

/// Carry out an order of a player, if players can give it.
pub(super) fn command(g: &mut Game, w: &World, v: &Value) -> Result<()> {
    let cmd: Command = serde_json::from_value(v["command"].clone())
        .map_err(|_| Error::invalid(t!("games.invalid_command")))?;
    if crate::admin_only(&cmd) || matches!(cmd, Command::Switch(_) | Command::Join { .. }) {
        return Err(Error::denied());
    }
    g.apply(w, cmd).map_err(Error::invalid)
}
pub(super) fn play(
    db: &mut Connection,
    w: &World,
    u: &User,
    cfg: &Config,
    path: &str,
    v: &Value,
    reader: &Language,
) -> Result<Value> {
    let id = field(v, "id")?;
    let tx = transaction(db)?;
    let (r, s, mut clock, rate): (usize, String, i64, i64) = tx
        .query_row(
            "SELECT s.region,c.state,c.tick_ms,COALESCE(p.rate,60) FROM campaigns c JOIN seats s ON c.id=s.campaign_id
        LEFT JOIN speeds p ON p.campaign_id=c.id WHERE c.id=?1 AND s.account_id=?2 AND c.archived=0",
            params![id, u.id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?
        .ok_or_else(Error::missing)?;
    let mut g = decode(&s, w)?;
    let time = now_ms();
    let before = (g.now, g.speed);
    advance(&mut g, w, &mut clock, time, rate);
    let home = g.region;
    g.region = r;
    if path != "/api/state" && (!g.active_region(r) || g.victory.finished()) {
        return Err(Error::invalid(t!("games.region_can_no_longer")));
    }
    if path == "/api/order" {
        command(&mut g, w, v)?;
    } else if path == "/api/spend" {
        billing::spend(&tx, cfg, u, id, &mut g, v)?;
    }
    g.region = home;
    if before != (g.now, g.speed) || path != "/api/state" {
        save(&tx, id, &g, clock)?;
    }
    tx.execute(
        "UPDATE seats SET seen_ms=?1 WHERE account_id=?2 AND campaign_id=?3 AND seen_ms<=?4",
        params![time, u.id, id, time - 1500],
    )?;
    let mut view = g.look(w, r);
    {
        let mut players=tx.prepare("SELECT region,name,seen_ms FROM seats JOIN accounts ON accounts.id=seats.account_id WHERE campaign_id=?1")?;
        let mut rows = players.query([id])?;
        while let Some(row) = rows.next()? {
            let region: usize = row.get(0)?;
            if let Some(p) = view.players.iter_mut().find(|p| p.region == region) {
                p.name = row.get(1)?;
                p.online = row.get::<_, i64>(2)? > time - 6000;
            }
        }
    }
    view.read(reader);
    let balance = billing::balance(&tx, cfg, &u.id)?;
    tx.commit()?;
    // Send lossless JSON through the JS bridge (permanent treaties use i64::MAX).
    Ok(json!({"state":state(&view)?,"balance":balance}))
}
