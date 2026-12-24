//! The record of what administrators, hosts and Stripe changed.
use super::*;

/// Who is behind a change: a signed-in administrator, or the computer that runs the host.
pub(super) struct Actor {
    pub name: String,
    pub id: Option<String>,
}
#[derive(Default, Clone, Copy)]
pub(super) struct About<'a> {
    pub user: Option<&'a str>,
    pub game: Option<&'a str>,
}
pub(super) fn note(
    db: &Connection,
    actor: &str,
    about: About,
    action: &str,
    detail: &str,
) -> Result<()> {
    db.execute(
        "INSERT INTO audit(id,created,actor,account_id,campaign_id,action,detail) VALUES (?1,?2,?3,?4,?5,?6,?7)",
        params![crypto::random(), now_ms(), actor, about.user, about.game, action, detail],
    )?;
    Ok(())
}
/// The newest entries first, for everything or for one account or campaign.
pub(super) fn recent(db: &Connection, about: About, before: i64, limit: usize) -> Result<Value> {
    let mut query = db.prepare(
        "SELECT x.created,x.actor,x.action,x.detail,x.account_id,a.name,x.campaign_id,c.title FROM audit x
        LEFT JOIN accounts a ON a.id=x.account_id LEFT JOIN campaigns c ON c.id=x.campaign_id
        WHERE (?1 IS NULL OR x.account_id=?1) AND (?2 IS NULL OR x.campaign_id=?2) AND x.created<?3
        ORDER BY x.created DESC,x.id LIMIT ?4",
    )?;
    let rows = query
        .query_map(params![about.user, about.game, before, limit], |r| {
            Ok(json!({
                "at":r.get::<_,i64>(0)?,"actor":r.get::<_,String>(1)?,"action":r.get::<_,String>(2)?,
                "detail":r.get::<_,String>(3)?,"user":r.get::<_,Option<String>>(4)?,
                "name":r.get::<_,Option<String>>(5)?,"game":r.get::<_,Option<String>>(6)?,
                "title":r.get::<_,Option<String>>(7)?
            }))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!(rows))
}
