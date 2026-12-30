//! Everything the server keeps about one player, for that player to read and to take along.
use super::*;
use auth::User;

/// Rows of one account as they are in the database, with the names of their columns.
fn rows(db: &Connection, id: &str, sql: &str) -> Result<Vec<Value>> {
    use rusqlite::types::ValueRef;
    let mut query = db.prepare(sql)?;
    let names: Vec<String> = query.column_names().into_iter().map(Into::into).collect();
    let all = query.query_map([id], |r| {
        let mut row = serde_json::Map::new();
        for (k, name) in names.iter().enumerate() {
            let value = match r.get_ref(k)? {
                ValueRef::Integer(n) => json!(n),
                ValueRef::Text(s) => json!(String::from_utf8_lossy(s)),
                _ => Value::Null,
            };
            row.insert(name.clone(), value);
        }
        Ok(Value::Object(row))
    })?;
    Ok(all.collect::<rusqlite::Result<_>>()?)
}
/// SQL for a column with Unix seconds as a date and a time.
macro_rules! time {
    ($column:literal) => {
        concat!("strftime('%Y-%m-%dT%H:%M:%SZ',", $column, ",'unixepoch')")
    };
}

pub(super) fn collect(db: &mut Connection, w: &World, u: &User) -> Result<Value> {
    let tx = transaction(db)?;
    let list = |sql| rows(&tx, &u.id, sql);
    let mut games = list(concat!(
        "SELECT c.id,c.title,s.region,c.owner_id=s.account_id AS yours,",
        time!("s.seen_ms/1000"),
        " AS last_seen FROM seats s JOIN campaigns c ON c.id=s.campaign_id WHERE s.account_id=?1"
    ))?;
    for game in &mut games {
        let room = rooms::Room::load(&tx, w, field(game, "id")?)?;
        let r = games::region(game)?;
        // Dates in a game are minutes since the start of 2026.
        let date = |at| -> Result<String> {
            let sql = "SELECT strftime('%Y-%m-%d %H:%M',1767225600+60*?1,'unixepoch')";
            Ok(tx.query_row(sql, [room.game.date(at)], |r| r.get(0))?)
        };
        let mut messages = vec![];
        for m in room.game.messages.iter().filter(|m| m.involves(r)) {
            messages.push(json!({
                "from":REGIONS[m.from],"to":REGIONS[m.to],"game_time":date(m.at)?,"text":m.text
            }))
        }
        let notes = room.game.diplomacy.proposals.iter();
        let notes = notes.filter(|p| p.from == r && !p.offer.note.is_empty());
        game["deal_messages"] = notes.map(|p| json!(p.offer.note)).collect();
        game["messages"] = json!(messages);
        game["region"] = json!(REGIONS[r]);
    }
    let mut all = json!({
        "account":list(concat!("SELECT a.id,a.name,a.email,n.name AS user_name,", time!("a.created"), " AS created,
            a.recovery_hash IS NOT NULL AS has_recovery_code,i.uid AS firebase_user,i.google AS google_account,
            i.verified AS email_verified FROM accounts a LEFT JOIN identities i ON i.account_id=a.id
            LEFT JOIN user_names n ON n.account_id=a.id WHERE a.id=?1"))?[0],
        "signed_in_devices":list(concat!("SELECT ", time!("expires"), " AS until FROM sessions WHERE account_id=?1"))?,
        "purchases":list(concat!("SELECT p.id,p.mode,p.coins AS tokens,p.cents,COALESCE(o.currency,'eur') AS currency,
            o.status,o.product AS stripe_product,p.checkout AS stripe_checkout,y.intent AS stripe_payment,", time!("p.created"), " AS created
            FROM purchases p LEFT JOIN payments y ON y.purchase_id=p.id LEFT JOIN orders o ON o.purchase_id=p.id WHERE p.account_id=?1 ORDER BY p.created"))?,
        "tokens":list(concat!("SELECT amount,description,", time!("created"), " AS created FROM ledger WHERE account_id=?1
            UNION ALL SELECT amount,reason,", time!("created"), " FROM adjustments WHERE account_id=?1 ORDER BY 3"))?,
        "tutorials":list(concat!("SELECT lesson,goal AS steps_done,", time!("tick_ms/1000"), " AS last_played,",
            time!("finished"), " AS completed FROM lessons WHERE account_id=?1 ORDER BY tick_ms"))?,
        // Without who did it, which can be somebody else.
        "activity":list(concat!("SELECT action,detail,", time!("created/1000"), " AS created FROM audit
            WHERE account_id=?1 ORDER BY audit.created"))?
    });
    all["games"] = json!(games);
    Ok(all)
}
