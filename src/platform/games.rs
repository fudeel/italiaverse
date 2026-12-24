use super::*;
use auth::User;

pub(super) fn list(db: &mut Connection, w: &World, u: &User) -> Result<Value> {
    refresh(db, w, Some(&u.id))?;
    let mut query=db.prepare("SELECT c.id,c.title,c.owner_id=s.account_id,c.invite,c.game_minute,c.updated,(c.archived=1 OR h.account_id IS NOT NULL),c.finished,s.region,
        (SELECT COUNT(*) FROM seats WHERE campaign_id=c.id),c.archived,COALESCE(p.pace,1),
        (SELECT COUNT(*) FROM seats WHERE campaign_id=c.id AND seen_ms>?2 AND account_id<>?1),c.state FROM campaigns c JOIN seats s ON s.campaign_id=c.id
        LEFT JOIN hidden_games h ON h.campaign_id=c.id AND h.account_id=s.account_id LEFT JOIN paces p ON p.campaign_id=c.id
        WHERE s.account_id=?1 ORDER BY 7,s.seen_ms DESC,c.updated DESC,c.id")?;
    let mut rows=query.query_map(params![u.id,now_ms()-6000],|r|{
        let owner=r.get::<_,bool>(2)?;
        Ok((r.get::<_,String>(13)?,json!({"id":r.get::<_,String>(0)?,"title":r.get::<_,String>(1)?,"owner":owner,
            "invite":if owner {r.get::<_,Option<String>>(3)?}else{None},
            "minute":r.get::<_,i64>(4)?,"updated":r.get::<_,i64>(5)?,"archived":r.get::<_,bool>(6)?,
            "finished":r.get::<_,bool>(7)?,"region":r.get::<_,usize>(8)?,"players":r.get::<_,usize>(9)?,"closed":r.get::<_,bool>(10)?,
            "pace":r.get::<_,i64>(11)?,"online":r.get::<_,usize>(12)?})))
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
        .ok_or_else(|| Error::invalid("Choose a region."))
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
    Ok(g)
}
pub(super) fn seat(db: &Connection, id: &str, u: &User, r: usize) -> Result<()> {
    db.execute(
        "INSERT INTO seats (campaign_id,account_id,region,seen_ms) VALUES (?1,?2,?3,?4)",
        params![id, u.id, r, now_ms()],
    )?;
    Ok(())
}
pub(super) fn create(db: &mut Connection, w: &World, u: &User, v: &Value) -> Result<Value> {
    let r = region(v)?;
    let title = rooms::title(v)?;
    let id = crypto::random();
    let invite = (v["shared"] == true).then(rooms::code);
    let mut g = Game::new(w, r);
    g.settle_climate(now_ms() as u64);
    g.speed = 1;
    g.seat(r, &u.name, true).map_err(Error::invalid)?;
    let tx = transaction(db)?;
    tx.execute("INSERT INTO campaigns(id,owner_id,title,invite,state,game_minute,updated,tick_ms) VALUES (?1,?2,?3,?4,?5,?6,?7,?8)",
        params![id,u.id,title,invite,state(&g)?,g.now,now(),now_ms()])?;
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
    let id: String = tx
        .query_row(
            "SELECT id FROM campaigns WHERE invite=?1 AND archived=0 AND finished=0",
            [invite],
            |r| r.get(0),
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
    let mut room = rooms::Room::open(&tx, w, &id)?;
    room.save(&tx)?;
    if room.game.victory.finished() {
        tx.commit()?;
        return Err(Error::invalid("Campaign ended."));
    }
    let free = room.free(&tx)?;
    if !claim {
        let players = room.players(&tx)?.len();
        tx.commit()?;
        return Ok(json!({"title":room.title,"free":free,"players":players,
            "minute":room.game.now,"owners":room.game.provinces.iter().map(|p|p.owner).collect::<Vec<_>>()}));
    }
    let r = region(v)?;
    if !free.contains(&r) {
        return Err(Error(
            409,
            "That seat is taken. Choose another region.".into(),
        ));
    }
    room.assign(&tx, u, r)?;
    room.save(&tx)?;
    tx.commit()?;
    Ok(json!({"id":id}))
}
pub(super) fn archive(db: &Connection, u: &User, v: &Value) -> Result<Value> {
    let archived = v["archived"]
        .as_bool()
        .ok_or_else(|| Error::invalid("Missing archive choice."))?;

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

// One simulated minute per real second at the normal pace. Retain the fraction
// across polls, server restarts and offline periods. Each simulation processes
// all events. A paused campaign does not catch up afterwards.
pub(super) fn advance(g: &mut Game, w: &World, clock: &mut i64, time: i64, pace: i64) {
    if *clock == 0 || pace == 0 {
        *clock = time;
    }
    let dt = time.saturating_sub(*clock) / 1000;
    if dt > 0 && !g.victory.finished() {
        g.tick(w, dt * pace);
        *clock += dt * 1000;
    }
    g.speed = if g.victory.finished() { 0 } else { pace as u32 };
}
pub(super) fn save(db: &Connection, id: &str, g: &Game, clock: i64) -> Result<()> {
    db.execute("UPDATE campaigns SET state=?1,game_minute=?2,tick_ms=?3,updated=?4,finished=?5 WHERE id=?6",
        params![state(g)?,g.now,clock,now(),g.victory.finished(),id])?;
    Ok(())
}
pub(super) fn refresh(db: &mut Connection, w: &World, user: Option<&str>) -> Result<()> {
    let tx = transaction(db)?;
    {
        let mut q=tx.prepare("SELECT id,state,tick_ms,COALESCE(p.pace,1) FROM campaigns LEFT JOIN paces p ON p.campaign_id=id WHERE archived=0 AND finished=0 AND tick_ms<=?1 AND (?2 IS NULL OR id IN (SELECT campaign_id FROM seats WHERE account_id=?2))")?;
        let time = now_ms();
        let mut rows = q.query(params![time - 1000, user])?;
        while let Some(row) = rows.next()? {
            let mut g = decode(&row.get::<_, String>(1)?, w)?;
            let mut clock = row.get(2)?;
            advance(&mut g, w, &mut clock, time, row.get(3)?);
            save(&tx, &row.get::<_, String>(0)?, &g, clock)?;
        }
    }
    tx.commit()?;
    Ok(())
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
    let (r, s, mut clock, pace): (usize, String, i64, i64) = tx
        .query_row(
            "SELECT s.region,c.state,c.tick_ms,COALESCE(p.pace,1) FROM campaigns c JOIN seats s ON c.id=s.campaign_id
        LEFT JOIN paces p ON p.campaign_id=c.id WHERE c.id=?1 AND s.account_id=?2 AND c.archived=0",
            params![id, u.id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )
        .optional()?
        .ok_or_else(Error::missing)?;
    let mut g = decode(&s, w)?;
    let time = now_ms();
    let before = (g.now, g.speed);
    advance(&mut g, w, &mut clock, time, pace);
    let home = g.region;
    g.region = r;
    if path != "/api/state" && (!g.active_region(r) || g.victory.finished()) {
        return Err(Error::invalid("This region can no longer issue orders."));
    }
    if path == "/api/order" {
        let cmd: Command = serde_json::from_value(v["command"].clone())
            .map_err(|_| Error::invalid("Invalid command."))?;
        if crate::admin_only(&cmd) || matches!(cmd, Command::Switch(_) | Command::Join { .. }) {
            return Err(Error::denied());
        }
        g.apply(w, cmd).map_err(Error::invalid)?;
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
    let balance = billing::balance(&tx, cfg, &u.id)?;
    tx.commit()?;
    // Send lossless JSON through the JS bridge (permanent treaties use i64::MAX).
    Ok(json!({"state":state(&view)?,"balance":balance}))
}
