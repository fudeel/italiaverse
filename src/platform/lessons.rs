//! The tutorials of an account. The host plays the scene and decides which goals are met, as it
//! does with a campaign. The first time that a lesson is completed the player gets its tokens.
use super::*;
use auth::User;
use versalis::{
    catalog::PRICES,
    game::SAVE_VERSION,
    tutorial::{LESSONS, Lesson},
};

/// The clock of a scene never catches up more than this, whenever the player comes back.
const CATCH_UP: i64 = 1500;
/// A scene that nobody continues for this long is dropped.
const FORGOTTEN: i64 = 30 * 24 * 3_600_000;

/// The cards of the dashboard.
pub(super) fn list(db: &Connection, u: &User) -> Result<Value> {
    let done = completed(db, u)?;
    let mut cards = vec![];
    for l in LESSONS {
        cards.push(json!({
            "code":l.code(),"title":l.title(),"line":l.line(),"icon":l.icon(),"done":done.contains(&l)
        }))
    }
    Ok(json!({"tokens":PRICES.lesson,"lessons":cards}))
}
fn completed(db: &Connection, u: &User) -> Result<Vec<Lesson>> {
    let sql = "SELECT lesson FROM lessons WHERE account_id=?1 AND finished IS NOT NULL";
    let mut query = db.prepare_cached(sql)?;
    let codes = query.query_map([&u.id], |r| r.get::<_, String>(0))?;
    let codes = codes.collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(codes.iter().filter_map(|c| Lesson::find(c)).collect())
}
/// Scenes that were left, from accounts that do not come back to them.
pub(super) fn prune(db: &Connection) -> Result<()> {
    db.execute(
        "UPDATE lessons SET state=NULL WHERE tick_ms<?1",
        [now_ms() - FORGOTTEN],
    )?;
    Ok(())
}
/// The scene as an earlier request left it. One from another release starts again.
fn resume(s: Option<String>) -> Option<Game> {
    let g: Game = serde_json::from_str(&s?).ok()?;
    (g.version == SAVE_VERSION).then_some(g)
}
/// Look at a lesson, give an order in it or start it. `start` is `open` for a page that goes on
/// where the player left and `again` for a new scene. Without it a lesson that ended, or that
/// another one took the place of, is gone.
pub(super) fn play(
    db: &mut Connection,
    w: &World,
    u: &User,
    cfg: &Config,
    v: &Value,
    reader: &Language,
) -> Result<Value> {
    let lesson = Lesson::find(field(v, "lesson")?).ok_or_else(Error::missing)?;
    let tx = transaction(db)?;
    let saved: Option<(Option<String>, usize, i64)> = tx
        .query_row(
            "SELECT state,goal,tick_ms FROM lessons WHERE account_id=?1 AND lesson=?2",
            [&u.id, lesson.code()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?;
    let (state, met, clock) = saved.unwrap_or_default();
    let time = now_ms();
    let open = resume(state).filter(|_| v["start"] != "again");
    if open.is_none() && v["start"].is_null() {
        return Err(Error::missing());
    }
    let fresh = open.is_none();
    let (mut g, met, mut clock) = match open {
        Some(g) => (g, met, clock.max(time - CATCH_UP)),
        None => {
            // One scene at a time is enough for a player, and it keeps the database small.
            tx.execute("UPDATE lessons SET state=NULL WHERE account_id=?1", [&u.id])?;
            (lesson.scene(w, &u.name).map_err(Error::invalid)?, 0, time)
        }
    };
    let before = (g.now, g.speed);
    games::advance(&mut g, w, &mut clock, time, lesson.pace(met) * 60);
    if !v["command"].is_null() {
        games::command(&mut g, w, v)?;
    }
    let goal = lesson.reached(w, &g, met);
    g.speed = lesson.pace(goal) as u32;
    let done = goal == lesson.goals().len();
    let moved = fresh || before != (g.now, g.speed) || goal != met || !v["command"].is_null();
    let mut gift = 0;
    if moved {
        let state = (!done).then(|| games::state(&g)).transpose()?;
        // The clock runs from now on, however long the player thought about the last step.
        let clock = if goal == met { clock } else { time };
        tx.execute(
            "INSERT INTO lessons(account_id,lesson,goal,state,tick_ms,finished) VALUES (?1,?2,?3,?4,?5,?6)
            ON CONFLICT(account_id,lesson) DO UPDATE SET goal=excluded.goal,state=excluded.state,
                tick_ms=excluded.tick_ms,finished=COALESCE(lessons.finished,excluded.finished)",
            params![u.id, lesson.code(), goal, state, clock, done.then(now)],
        )?;
        if done {
            gift = billing::reward(&tx, cfg, &u.id, lesson)?
        }
    }
    let after = if done { completed(&tx, u)? } else { vec![] };
    let next = LESSONS.into_iter().find(|l| done && !after.contains(l));
    let mut view = g.look(w, g.region);
    if let Some(p) = view.players.first_mut() {
        p.online = true
    }
    view.read(reader);
    let balance = billing::balance(&tx, cfg, &u.id)?;
    tx.commit()?;
    Ok(json!({
        "state":games::state(&view)?,"balance":balance,"lesson":{
            "lesson":lesson.code(),"goal":goal,"fresh":fresh,"done":done,"gift":gift,
            "next":next.map(Lesson::code)
        }
    }))
}
