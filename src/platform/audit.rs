//! The record of what administrators, hosts and Stripe changed.
use super::*;
use versalis::{
    language::{CLOSE, NEXT},
    lobby::FORMER,
};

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
/// Keep the entries of a year.
pub(super) fn prune(db: &Connection) -> Result<()> {
    let year = 365 * 24 * 3_600_000;
    db.execute("DELETE FROM audit WHERE created<?1", [now_ms() - year])?;
    Ok(())
}
/// The entries follow the name of an account, also when a deletion leaves none. Somebody else
/// with the same name keeps theirs.
pub(super) fn rename(db: &Connection, id: &str, from: &str, to: &str) -> Result<()> {
    db.execute(
        "UPDATE audit SET actor=?3 WHERE actor=?2 AND (account_id=?1
            OR NOT EXISTS (SELECT 1 FROM accounts a WHERE a.id=audit.account_id AND a.name=?2))",
        [id, from, to],
    )?;
    // A coded text has its parts between these characters. What a host did to a guest is an entry
    // of the host, and only the name tells who the guest was.
    for end in [NEXT, CLOSE] {
        let part = |name: &str| format!("{NEXT}{name}{end}");
        db.execute(
            "UPDATE audit SET detail=REPLACE(detail,?3,?4) WHERE account_id=?1
                OR action IN ('remove','transfer')
                AND NOT EXISTS (SELECT 1 FROM accounts a WHERE a.id<>?1 AND a.name=?2)",
            [id, from, &part(from), &part(to)],
        )?;
    }
    Ok(())
}
/// The newest entries first, for everything or for one account or campaign. A deleted account
/// has no name.
pub(super) fn recent(db: &Connection, about: About, before: i64, limit: usize) -> Result<Value> {
    let mut query = db.prepare(
        "SELECT x.created,x.actor,x.action,x.detail,x.account_id,NULLIF(a.name,?5),x.campaign_id,c.title FROM audit x
        LEFT JOIN accounts a ON a.id=x.account_id LEFT JOIN campaigns c ON c.id=x.campaign_id
        WHERE (?1 IS NULL OR x.account_id=?1) AND (?2 IS NULL OR x.campaign_id=?2) AND x.created<?3
        ORDER BY x.created DESC,x.id LIMIT ?4",
    )?;
    let rows = query
        .query_map(params![about.user, about.game, before, limit, FORMER], |r| {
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_leaves_the_record_and_old_entries_too() {
        versalis::language::speak_coded();
        let db = Connection::open_in_memory().unwrap();
        migrate(&db).unwrap();
        db.execute_batch(
            "INSERT INTO accounts(id,email,name,password_hash,created) VALUES
                ('host','a@example.invalid','Ada','x',1),('guest','b@example.invalid','Bea','x',1),
                ('other','c@example.invalid','Cleo','x',1),('twin','d@example.invalid','Cleo','x',1);",
        )
        .unwrap();
        let by = |id: &'static str| About {
            user: Some(id),
            ..Default::default()
        };
        let left = |name: &str| t!("coalitions.left", name, "Lazio");
        note(&db, "Bea", by("guest"), "leave", &left("Bea")).unwrap();
        note(&db, "Ada", by("host"), "remove", &left("Bea")).unwrap();
        note(&db, "Cleo", by("twin"), "leave", &left("Cleo")).unwrap();
        rename(&db, "guest", "Bea", "Nobody").unwrap();
        rename(&db, "other", "Cleo", "Nobody").unwrap();
        let mut query = db
            .prepare("SELECT actor,detail FROM audit ORDER BY rowid")
            .unwrap();
        let all: Vec<(String, String)> = query
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .map(|row| row.unwrap())
            .collect();
        let entry = |actor: &str, name: &str| (actor.to_owned(), left(name).to_string());
        assert_eq!(
            all,
            [
                entry("Nobody", "Nobody"),
                entry("Ada", "Nobody"),
                entry("Cleo", "Cleo")
            ]
        );
        let days = |n: i64| now_ms() - n * 24 * 3_600_000;
        db.execute("UPDATE audit SET created=?1 WHERE rowid=1", [days(366)])
            .unwrap();
        db.execute("UPDATE audit SET created=?1 WHERE rowid=2", [days(364)])
            .unwrap();
        prune(&db).unwrap();
        let count = |db: &Connection| db.query_row("SELECT COUNT(*) FROM audit", [], |r| r.get(0));
        assert_eq!(count(&db), Ok(2));
    }
}
