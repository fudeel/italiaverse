//! Local management console. HTTP access is gated by the simulator's loopback checks.
use super::*;

fn inventory(db: &mut Connection, w: &World, cfg: &Config) -> Result<Value> {
    games::refresh(db, w, None)?;
    let tx = db.transaction()?;
    let mut users = Vec::new();
    let mut campaigns = Vec::new();
    {
        let mut query=tx.prepare("SELECT id,name,email,created,EXISTS(SELECT 1 FROM suspended_accounts WHERE account_id=a.id),(SELECT COUNT(*) FROM sessions WHERE account_id=a.id AND expires>?1) FROM accounts a ORDER BY name,email")?;
        let mut rows = query.query([now()])?;
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            users.push(json!({"id":id,"name":row.get::<_,String>(1)?,"email":row.get::<_,String>(2)?,"created":row.get::<_,i64>(3)?,"suspended":row.get::<_,bool>(4)?,"sessions":row.get::<_,usize>(5)?,"coins":billing::balance(&tx,cfg,&id)?}));
        }
        let mut query=tx.prepare("SELECT id,title,owner_id,invite,state,archived FROM campaigns ORDER BY updated DESC,id")?;
        let mut rows = query.query([])?;
        let mut seats = tx.prepare(
            "SELECT account_id,region,seen_ms FROM seats WHERE campaign_id=?1 ORDER BY region",
        )?;
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            let g = games::decode(&row.get::<_, String>(4)?, w)?;
            let players=seats.query_map([&id],|s|Ok(json!({"id":s.get::<_,String>(0)?,"region":s.get::<_,usize>(1)?,"online":s.get::<_,i64>(2)?>now_ms()-6000})))?.collect::<rusqlite::Result<Vec<_>>>()?;
            let free: Vec<_> = (0..20)
                .filter(|&r| {
                    g.active_region(r) && !g.human(r) && !players.iter().any(|p| p["region"] == r)
                })
                .collect();
            campaigns.push(json!({"id":id,"title":row.get::<_,String>(1)?,"owner":row.get::<_,String>(2)?,"invite":row.get::<_,Option<String>>(3)?,"closed":row.get::<_,bool>(5)?,"finished":g.victory.finished(),"minute":g.now,"players":players,"free":free}));
        }
    }
    tx.commit()?;
    Ok(json!({"users":users,"games":campaigns,"regions":REGIONS}))
}
pub(super) fn manage(db: &mut Connection, w: &World, cfg: &Config, v: &Value) -> Result<Value> {
    let op = field(v, "op")?;
    if op == "list" {
        return inventory(db, w, cfg);
    }
    if op == "register" {
        let hash = crypto::password(field(v, "password")?)?;
        let id = crypto::random();
        if db.execute("INSERT INTO accounts(id,email,name,password_hash,created) VALUES (?1,?2,?3,?4,?5) ON CONFLICT(email) DO NOTHING", params![id,auth::email(v)?,auth::name(v)?,hash,now()])?==0 {
            return Err(Error::invalid("Email already registered."));
        }
        return Ok(json!({"user":id}));
    }
    let uid = field(v, "user")?;
    let u = db
        .query_row(
            "SELECT id,name,email,created FROM accounts WHERE id=?1",
            [uid],
            |r| {
                Ok(auth::User {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    email: r.get(2)?,
                    created: r.get(3)?,
                    recovery: false,
                })
            },
        )
        .optional()?
        .ok_or_else(Error::missing)?;
    if op == "create" {
        return games::create(db, w, &u, v);
    }
    let tx = transaction(db)?;
    let mut result = json!({});
    match op {
        "profile" => {
            if exists(
                &tx,
                "SELECT 1 FROM accounts WHERE email=?1 AND id<>?2",
                params![auth::email(v)?, uid],
            )? {
                return Err(Error::invalid("Email already registered."));
            }
            tx.execute(
                "UPDATE accounts SET name=?1,email=?2 WHERE id=?3",
                params![auth::name(v)?, auth::email(v)?, uid],
            )?;
        }
        "resume" => {
            tx.execute("DELETE FROM suspended_accounts WHERE account_id=?1", [uid])?;
        }
        "suspend" | "logout" | "recovery" => {
            if op == "suspend" {
                tx.execute(
                    "INSERT INTO suspended_accounts(account_id) VALUES (?1) ON CONFLICT DO NOTHING",
                    [uid],
                )?;
            }
            if op == "recovery" {
                let code = crypto::random();
                tx.execute(
                    "UPDATE accounts SET recovery_hash=?1 WHERE id=?2",
                    params![crypto::digest(&code), uid],
                )?;
                result = json!({"code":code});
            }
            tx.execute("DELETE FROM sessions WHERE account_id=?1", [uid])?;
        }
        "assign" | "remove" | "transfer" | "close" | "reopen" => {
            let id = field(v, "id")?;
            let (owner, s, mut clock, closed): (String, String, i64, bool) = tx
                .query_row(
                    "SELECT owner_id,state,tick_ms,archived FROM campaigns WHERE id=?1",
                    [id],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
                )
                .optional()?
                .ok_or_else(Error::missing)?;
            let mut g = games::decode(&s, w)?;
            if !closed {
                games::advance(&mut g, w, &mut clock, now_ms());
            }
            let current: Option<usize> = tx
                .query_row(
                    "SELECT region FROM seats WHERE campaign_id=?1 AND account_id=?2",
                    params![id, uid],
                    |r| r.get(0),
                )
                .optional()?;
            if matches!(op, "close" | "reopen") {
                if closed != (op == "reopen") {
                    return Err(Error::invalid(
                        "Refresh to see the current campaign status.",
                    ));
                }
                tx.execute(
                    "UPDATE campaigns SET archived=?1 WHERE id=?2",
                    params![!closed, id],
                )?;
                if closed {
                    clock = now_ms();
                }
            } else if g.victory.finished() {
                return Err(Error::invalid("Finished campaign rosters are locked."));
            } else if op == "transfer" {
                let r = current.ok_or_else(Error::missing)?;
                if !g.human(r) {
                    return Err(Error::invalid("Choose an active player."));
                }
                for p in &mut g.players {
                    p.host = p.region == r;
                }
                g.region = r;
                tx.execute(
                    "UPDATE campaigns SET owner_id=?1 WHERE id=?2",
                    params![uid, id],
                )?;
            } else {
                if op == "remove" && owner == uid {
                    return Err(Error::invalid(
                        "Transfer ownership before removing the owner.",
                    ));
                }
                if let Some(old) = current {
                    g.unseat(old);
                    tx.execute(
                        "DELETE FROM seats WHERE campaign_id=?1 AND account_id=?2",
                        params![id, uid],
                    )?;
                } else if op == "remove" {
                    return Err(Error::missing());
                }
                if op == "assign" {
                    let r = games::region(v)?;
                    g.seat(r, &u.name, owner == uid).map_err(Error::invalid)?;
                    games::seat(&tx, id, &u, r)?;
                    if owner == uid {
                        g.region = r;
                    }
                }
            }
            games::save(&tx, id, &g, clock)?;
        }
        _ => return Err(Error::invalid("Unknown admin operation.")),
    }
    tx.commit()?;
    Ok(result)
}
