use super::*;
use auth::User;

pub(super) fn list(db: &Connection, u: &User) -> Result<Value> {
    let mut query=db.prepare("SELECT c.id,c.title,c.owner_id=s.account_id,c.invite,c.game_minute,c.updated,c.archived,c.finished,s.region,
        (SELECT COUNT(*) FROM seats WHERE campaign_id=c.id) FROM campaigns c JOIN seats s ON s.campaign_id=c.id
        WHERE s.account_id=?1 ORDER BY c.archived,s.seen_ms DESC,c.updated DESC,c.id")?;
    let rows=query.query_map([&u.id],|r|{
        let owner=r.get::<_,bool>(2)?;
        Ok(json!({"id":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,"owner":owner,
            "invite":if owner {r.get::<_,Option<String>>(3)?}else{None},
            "minute":r.get::<_,i64>(4)?,"updated":r.get::<_,i64>(5)?,"archived":r.get::<_,bool>(6)?,
            "finished":r.get::<_,bool>(7)?,"region":r.get::<_,usize>(8)?,"players":r.get::<_,usize>(9)?}))
    })?.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!(rows))
}
fn region(v: &Value) -> Result<usize> {
    v["region"]
        .as_u64()
        .filter(|&r| r < 20)
        .map(|r| r as usize)
        .ok_or_else(|| Error::invalid("Choose a region."))
}
fn state(g: &Game) -> Result<String> {
    serde_json::to_string(g).map_err(|_| Error::internal())
}
fn decode(s: &str, w: &World) -> Result<Game> {
    let mut g: Game = serde_json::from_str(s).map_err(|_| Error::internal())?;
    if g.version != versalis::game::SAVE_VERSION {
        g.migrate(w).map_err(|_| Error::internal())?;
    }
    Ok(g)
}
fn seat(db: &Connection, id: &str, u: &User, r: usize) -> Result<()> {
    db.execute(
        "INSERT INTO seats (campaign_id,account_id,region,seen_ms) VALUES (?1,?2,?3,?4)",
        params![id, u.id, r, now_ms()],
    )?;
    Ok(())
}
pub(super) fn create(db: &mut Connection, w: &World, u: &User, v: &Value) -> Result<Value> {
    let r = region(v)?;
    let title = field(v, "title")?.trim();
    if !(1..=48).contains(&title.chars().count()) || title.chars().any(char::is_control) {
        return Err(Error::invalid(
            "Give this campaign a name of 1–48 characters.",
        ));
    }
    let id = crypto::random();
    let invite = (v["shared"] == true).then(|| crypto::random()[..20].to_owned());
    let mut g = Game::new(w, r);
    g.seat(r, &u.name, true).map_err(Error::invalid)?;
    let tx = transaction(db)?;
    tx.execute("INSERT INTO campaigns(id,owner_id,title,invite,state,game_minute,updated) VALUES (?1,?2,?3,?4,?5,?6,?7)",
        params![id,u.id,title,invite,state(&g)?,g.now,now()])?;
    seat(&tx, &id, u, r)?;
    tx.commit()?;
    Ok(json!({"id":id}))
}
pub(super) fn join(
    db: &mut Connection,
    w: &World,
    u: &User,
    v: &Value,
    claim: bool,
) -> Result<Value> {
    let invite = field(v, "invite")?.trim().to_lowercase();
    let tx = transaction(db)?;
    let (id, title, s): (String, String, String) = tx
        .query_row(
            "SELECT id,title,state FROM campaigns WHERE invite=?1 AND archived=0 AND finished=0",
            [invite],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or_else(|| Error(404, "Invite invalid or campaign closed.".into()))?;
    if exists(
        &tx,
        "SELECT 1 FROM seats WHERE campaign_id=?1 AND account_id=?2",
        params![id, u.id],
    )? {
        return Err(Error(
            409,
            "This campaign is already on your dashboard.".into(),
        ));
    }
    let mut g = decode(&s, w)?;
    let free: Vec<_> = (0..20)
        .filter(|&r| !g.human(r) && g.active_region(r))
        .collect();
    if !claim {
        return Ok(json!({"title":title,"free":free}));
    }
    let r = region(v)?;
    if !free.contains(&r) {
        return Err(Error(
            409,
            "That seat is taken. Choose another region.".into(),
        ));
    }
    g.seat(r, &u.name, false).map_err(Error::invalid)?;
    seat(&tx, &id, u, r)?;
    tx.execute(
        "UPDATE campaigns SET state=?1,updated=?2 WHERE id=?3",
        params![state(&g)?, now(), id],
    )?;
    tx.commit()?;
    Ok(json!({"id":id}))
}
pub(super) fn archive(db: &Connection, u: &User, v: &Value) -> Result<Value> {
    let archived = v["archived"]
        .as_bool()
        .ok_or_else(|| Error::invalid("Missing archive choice."))?;
    if db.execute(
        "UPDATE campaigns SET archived=?1,tick_ms=0,updated=?2 WHERE id=?3 AND owner_id=?4",
        params![archived, now(), field(v, "id")?, u.id],
    )? != 1
    {
        return Err(Error::denied());
    }
    Ok(json!({}))
}

fn allowed(cmd: &Command, owner: bool) -> bool {
    match cmd {
        Command::Switch(_)
        | Command::Reset(_)
        | Command::Join { .. }
        | Command::Funds { .. }
        | Command::Edit { .. }
        | Command::Configure(_) => false,
        _ => owner || !crate::admin_only(cmd),
    }
}

/// A running clock advances while at least one player is polling. Fractional
/// game minutes stay in the timestamp. A server restart or idle game pauses it.
fn advance(g: &mut Game, w: &World, clock: &mut i64, time: i64) {
    if g.speed == 0 {
        *clock = 0;
        return;
    }
    let elapsed = time - *clock;
    if *clock == 0 || !(0..=6000).contains(&elapsed) {
        g.speed = 0;
        *clock = 0;
        return;
    }
    let dt = elapsed * i64::from(g.speed) / 100;
    if dt > 0 {
        g.tick(w, dt);
        *clock += dt * 100 / i64::from(g.speed.max(1));
    }
}

pub(super) fn play(
    db: &mut Connection,
    w: &World,
    u: &User,
    cfg: &Config,
    path: &str,
    v: &Value,
) -> Result<Value> {
    let id = field(v, "id")?;
    let tx = transaction(db)?;
    let (r,owner,s,mut clock):(usize,bool,String,i64)=tx.query_row(
        "SELECT s.region,c.owner_id=s.account_id,c.state,c.tick_ms FROM campaigns c JOIN seats s ON c.id=s.campaign_id
        WHERE c.id=?1 AND s.account_id=?2 AND c.archived=0",params![id,u.id],
        |r|Ok((r.get(0)?,r.get(1)?,r.get(2)?,r.get(3)?))).optional()?.ok_or_else(Error::missing)?;
    let mut g = decode(&s, w)?;
    let time = now_ms();
    let before = (g.now, g.speed);
    advance(&mut g, w, &mut clock, time);
    let home = g.region;
    g.region = r;
    if path == "/api/order" {
        let cmd: Command = serde_json::from_value(v["command"].clone())
            .map_err(|_| Error::invalid("Invalid command."))?;
        if !allowed(&cmd, owner) {
            return Err(Error::denied());
        }
        if matches!(cmd, Command::Speed(_)) {
            clock = time;
        }
        g.apply(w, cmd).map_err(Error::invalid)?;
    } else if path == "/api/spend" {
        billing::spend(&tx, cfg, u, id, &mut g, v)?;
    }
    g.region = home;
    if before != (g.now, g.speed) || path != "/api/state" {
        tx.execute("UPDATE campaigns SET state=?1, game_minute=?2, tick_ms=?3, updated=?4,finished=?5 WHERE id=?6",
            params![state(&g)?,g.now,if g.speed==0{0}else{clock},now(),g.victory.finished(),id])?;
    }
    tx.execute(
        "UPDATE seats SET seen_ms=?1 WHERE account_id=?2 AND campaign_id=?3 AND seen_ms<=?4",
        params![time, u.id, id, time - 1500],
    )?;
    let mut view = g.view(r);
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
    let balance = billing::balance(&tx, cfg, &u.id)?;
    tx.commit()?;
    // Send lossless JSON through the JS bridge (permanent treaties use i64::MAX).
    Ok(json!({"state":state(&view)?,"balance":balance}))
}
