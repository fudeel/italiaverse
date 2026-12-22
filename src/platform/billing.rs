//! Server-priced Checkout. Both the return page and signed webhook use the
//! same settlement transaction. An order can credit its original buyer once.
use super::*;
use auth::User;
use std::{
    io::Write,
    process::{Command as Process, Stdio},
};
use versalis::game::MAX_FUNDS;

#[derive(serde::Serialize)]
pub(super) struct Pack {
    code: &'static str,
    coins: i64,
    cents: i64,
}
pub(super) const PACKS: [Pack; 3] = [
    Pack {
        code: "pocket",
        coins: 100,
        cents: 199,
    },
    Pack {
        code: "reserve",
        coins: 300,
        cents: 499,
    },
    Pack {
        code: "vault",
        coins: 700,
        cents: 999,
    },
];
#[derive(serde::Serialize)]
pub(super) struct Boost {
    code: &'static str,
    label: &'static str,
    cost: i64,
    gold: i64,
    power: i64,
}
pub(super) const BOOSTS: [Boost; 2] = [
    Boost {
        code: "gold",
        label: "Treasury grant",
        cost: 50,
        gold: 500,
        power: 0,
    },
    Boost {
        code: "power",
        label: "Diplomatic support",
        cost: 30,
        gold: 0,
        power: 25,
    },
];
fn unavailable() -> Error {
    Error(
        503,
        "Payments unavailable. Check your purchase history before retrying.".into(),
    )
}
pub(super) fn balance(db: &Connection, cfg: &Config, id: &str) -> Result<i64> {
    Ok(db.query_row(
        "SELECT COALESCE(SUM(amount),0) FROM ledger WHERE account_id=?1 AND mode=?2",
        params![id, cfg.mode],
        |r| r.get(0),
    )?)
}
pub(super) fn history(db: &Connection, cfg: &Config, u: &User) -> Result<Value> {
    let mut stmt = db.prepare(
        "SELECT l.amount,l.description,l.created,c.title,p.cents FROM ledger l
        LEFT JOIN campaigns c ON c.id=l.campaign_id LEFT JOIN purchases p ON p.id=l.purchase_id
        WHERE l.account_id=?1 AND l.mode=?2 ORDER BY l.created DESC,l.id DESC LIMIT 100",
    )?;
    let entries=stmt.query_map(params![u.id,cfg.mode],|r|Ok(json!({
        "amount":r.get::<_,i64>(0)?,"description":r.get::<_,String>(1)?,"created":r.get::<_,i64>(2)?,
        "campaign":r.get::<_,Option<String>>(3)?,"cents":r.get::<_,Option<i64>>(4)?
    })))?.collect::<rusqlite::Result<Vec<_>>>()?;
    let mut stmt=db.prepare("SELECT p.id,p.coins FROM purchases p LEFT JOIN ledger l ON l.purchase_id=p.id
        WHERE p.account_id=?1 AND p.mode=?2 AND p.checkout IS NOT NULL AND l.id IS NULL AND p.created>?3 ORDER BY p.created DESC LIMIT 10")?;
    let pending = stmt
        .query_map(params![u.id, cfg.mode, now() - 86400], |r| {
            Ok(json!({"id":r.get::<_,String>(0)?,"coins":r.get::<_,i64>(1)?}))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!({"entries":entries,"pending":pending,"balance":balance(db,cfg,&u.id)?}))
}
fn request_id(u: &User, cfg: &Config, v: &Value, category: &str) -> Result<String> {
    if cfg.mode == "disabled" {
        return Err(unavailable());
    }
    let nonce = field(v, "nonce")?;
    if nonce.len() != 32 || !nonce.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Error::invalid("Invalid request ID."));
    }
    Ok(crypto::digest(&format!(
        "{category}:{}:{}:{nonce}",
        cfg.mode, u.id
    )))
}
pub(super) fn spend(
    tx: &rusqlite::Transaction,
    cfg: &Config,
    u: &User,
    id: &str,
    g: &mut Game,
    v: &Value,
) -> Result<()> {
    let key = request_id(u, cfg, v, "spend")?;
    if exists(tx, "SELECT 1 FROM ledger WHERE id=?1", [&key])? {
        return Ok(());
    }
    if g.victory.finished() || !g.active_region(g.region) {
        return Err(Error::invalid("Select a region in an active campaign."));
    }
    let boost = BOOSTS
        .iter()
        .find(|b| v["boost"] == b.code)
        .ok_or_else(|| Error::invalid("Unknown boost."))?;
    if balance(tx, cfg, &u.id)? < boost.cost {
        return Err(Error::invalid("You need more coins for this boost."));
    }
    let funds = &mut g.regions[g.region];
    if funds.gold > MAX_FUNDS - boost.gold || funds.power > MAX_FUNDS - boost.power {
        return Err(Error::invalid("Your reserves are full."));
    }
    funds.gold += boost.gold;
    funds.power += boost.power;
    g.record(
        "coins",
        format!(
            "{} received {} (+{} {})",
            REGIONS[g.region],
            boost.label,
            boost.gold + boost.power,
            if boost.gold != 0 { "gold" } else { "influence" }
        ),
        None,
    );
    tx.execute("INSERT INTO ledger(id,account_id,mode,amount,campaign_id,description,created) VALUES (?1,?2,?3,?4,?5,?6,?7)",
        params![key,u.id,cfg.mode,-boost.cost,id,boost.label,now()])?;
    Ok(())
}

pub(super) fn probe(cfg: &Config) {
    match stripe(cfg, "balance", None) {
        Ok(_) => println!("Stripe connected."),
        Err(_) => eprintln!(
            "Stripe probe failed. Checkout will retry on demand. No simulated credit will be issued."
        ),
    }
}

/// curl uses the platform trust store. The secret never appears in the
/// command line, URL, browser, or logs. All form fields are server-generated.
fn stripe(cfg: &Config, path: &str, form: Option<(&str, String)>) -> Result<Value> {
    if !cfg.stripe() {
        return Err(unavailable());
    }
    #[cfg(windows)]
    let curl = std::path::PathBuf::from(
        std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into()),
    )
    .join("System32/curl.exe");
    #[cfg(not(windows))]
    let curl = "/usr/bin/curl";
    let mut cmd = Process::new(curl);
    cmd.args([
        "-q",
        "--silent",
        "--fail",
        "--proto",
        "=https",
        "--max-time",
        "8",
        "--connect-timeout",
        "3",
        "--config",
        "-",
    ])
    .arg(format!("https://api.stripe.com/v1/{path}"))
    .env_remove("STRIPE_SECRET_KEY")
    .env_remove("STRIPE_WEBHOOK_SECRET")
    .stdin(Stdio::piped())
    .stdout(Stdio::piped())
    .stderr(Stdio::null());
    if let Some((id, data)) = form {
        cmd.arg("-H")
            .arg(format!("Idempotency-Key: {id}"))
            .arg("--data")
            .arg(data);
    }
    let mut child = cmd.spawn().map_err(|_| unavailable())?;
    let wrote = writeln!(
        child.stdin.take().unwrap(),
        "header = \"Authorization: Bearer {}\"",
        cfg.secret
    );
    let response = child.wait_with_output().map_err(|_| unavailable())?;
    if wrote.is_err() || !response.status.success() {
        return Err(unavailable());
    }
    serde_json::from_slice(&response.stdout).map_err(|_| unavailable())
}
fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
                (b as char).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}
pub(super) fn checkout(db: &mut Connection, cfg: &Config, u: &User, v: &Value) -> Result<Value> {
    let key = request_id(u, cfg, v, "purchase")?;
    let pack = PACKS
        .iter()
        .find(|p| v["pack"] == p.code)
        .ok_or_else(|| Error::invalid("Unknown pack."))?;
    let tx = transaction(db)?;
    tx.execute("INSERT INTO purchases(id,account_id,mode,coins,cents,created) VALUES (?1,?2,?3,?4,?5,?6) ON CONFLICT(id) DO NOTHING",
        params![key,u.id,cfg.mode,pack.coins,pack.cents,now()])?;
    if !exists(
        &tx,
        "SELECT 1 FROM purchases WHERE id=?1 AND coins=?2 AND cents=?3",
        params![key, pack.coins, pack.cents],
    )? {
        return Err(Error(
            409,
            "Order details changed. Start a new order.".into(),
        ));
    }
    if cfg.mode == "local" {
        credit(&tx, &key, "local")?;
        tx.commit()?;
        return Ok(json!({"credited":true}));
    }
    tx.commit()?;
    let success = encode(&format!("{}/game/credits?order={key}", cfg.base));
    let cancel = encode(&format!("{}/game/credits?cancelled=1", cfg.base));
    let form = format!(
        "mode=payment&client_reference_id={key}&success_url={success}&cancel_url={cancel}&line_items[0][quantity]=1&line_items[0][price_data][currency]=eur&line_items[0][price_data][unit_amount]={}&line_items[0][price_data][product_data][name]=ItaliaVersalis%20{}%20coins",
        pack.cents, pack.coins
    );
    let response = stripe(cfg, "checkout/sessions", Some((&key, form)))?;
    let url = field(&response, "url")?;
    let checkout = field(&response, "id")?;
    if !url.starts_with("https://checkout.stripe.com/")
        || !checkout.starts_with("cs_")
        || !checkout
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return Err(unavailable());
    }
    if db.execute(
        "UPDATE purchases SET checkout=?1 WHERE id=?2 AND (checkout IS NULL OR checkout=?1)",
        params![checkout, key],
    )? != 1
    {
        return Err(unavailable());
    }
    Ok(json!({"url":url}))
}
fn credit(tx: &rusqlite::Transaction, key: &str, mode: &str) -> Result<()> {
    tx.execute(
        "INSERT INTO ledger (id,account_id,mode,amount,purchase_id,description,created)
        SELECT ?1,account_id,mode,coins,id,?2,?3 FROM purchases WHERE id=?4 AND mode=?5
        ON CONFLICT(purchase_id) DO NOTHING",
        params![
            crypto::random(),
            if mode == "local" {
                "Simulated purchase"
            } else {
                "Stripe Checkout"
            },
            now(),
            key,
            mode
        ],
    )?;
    Ok(())
}
fn settle(db: &mut Connection, cfg: &Config, session: &Value) -> Result<Value> {
    let tx = transaction(db)?;
    if !cfg.stripe()
        || session["mode"] != "payment"
        || session["livemode"] != (cfg.mode == "live")
        || session["currency"] != "eur"
    {
        return Err(Error::invalid("Unexpected payment details."));
    }
    let key = field(session, "client_reference_id")?;
    let sid = field(session, "id")?;
    let cents = session["amount_total"]
        .as_i64()
        .ok_or_else(|| Error::invalid("Missing payment amount."))?;
    if !exists(
        &tx,
        "SELECT 1 FROM purchases WHERE id=?1 AND checkout=?2 AND cents=?3 AND mode=?4",
        params![key, sid, cents, cfg.mode],
    )? {
        return Err(Error::invalid("Unknown payment."));
    }
    let paid = session["payment_status"] == "paid" && session["status"] == "complete";
    if paid {
        credit(&tx, key, cfg.mode)?;
    }
    tx.commit()?;
    Ok(json!({"credited":paid}))
}
pub(super) fn confirm(db: &mut Connection, cfg: &Config, u: &User, v: &Value) -> Result<Value> {
    let sid:String=db.query_row("SELECT checkout FROM purchases WHERE id=?1 AND account_id=?2 AND mode=?3 AND checkout IS NOT NULL",
        params![field(v,"order")?,u.id,cfg.mode],|r|r.get(0)).optional()?.ok_or_else(||Error::invalid("Unknown checkout."))?;
    let session = stripe(cfg, &format!("checkout/sessions/{sid}"), None)?;
    settle(db, cfg, &session)
}
pub(super) fn webhook(
    db: &mut Connection,
    cfg: &Config,
    header: &str,
    bytes: &[u8],
) -> Result<Value> {
    if !cfg.stripe() {
        return Err(unavailable());
    }
    let invalid = || Error(400, "Invalid webhook signature.".into());
    let parts = header.split(',').map(str::trim);
    let t = parts
        .clone()
        .find_map(|s| s.strip_prefix("t="))
        .ok_or_else(invalid)?;
    if now().abs_diff(t.parse().map_err(|_| invalid())?) > 300 {
        return Err(invalid());
    }
    let message = [t.as_bytes(), b".", bytes].concat();
    let mac = crypto::signature(&cfg.webhook, &message)?;
    if !parts
        .filter_map(|s| s.strip_prefix("v1="))
        .any(|s| crypto::equal(s, &mac))
    {
        return Err(invalid());
    }
    let event: Value = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    match event["type"].as_str() {
        Some("checkout.session.completed" | "checkout.session.async_payment_succeeded") => {
            settle(db, cfg, &event["data"]["object"])
        }
        _ => Ok(json!({})),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_payments_are_exact_idempotent_and_isolated() {
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch(include_str!("../../migrations/001_platform.sql"))
            .unwrap();
        db.execute_batch("INSERT INTO accounts(id,email,name,password_hash,created) VALUES('buyer','a@example.invalid','Ada','x',1);
            INSERT INTO purchases VALUES('order','buyer','test',100,199,'cs_test_checkout',2);").unwrap();
        let mut cfg = Config {
            db: Default::default(),
            public: None,
            base: String::new(),
            mode: "test",
            secret: String::new(),
            webhook: "whsec_sample".into(),
        };
        let mut payment = json!({"id":"cs_test_checkout","mode":"payment","livemode":false,
            "currency":"eur","client_reference_id":"order","amount_total":199,
            "status":"complete","payment_status":"unpaid"});
        assert_eq!(settle(&mut db, &cfg, &payment).unwrap()["credited"], false);
        payment["payment_status"] = json!("paid");
        for (field, bad) in [
            ("id", json!("cs_unknown")),
            ("amount_total", json!(1)),
            ("currency", json!("usd")),
            ("livemode", json!(true)),
            ("client_reference_id", json!("other")),
        ] {
            let mut wrong = payment.clone();
            wrong[field] = bad;
            assert!(settle(&mut db, &cfg, &wrong).is_err());
        }
        let event =
            json!({"type":"checkout.session.completed","data":{"object":payment}}).to_string();
        let signed = |time: i64| {
            let mac =
                crypto::signature(&cfg.webhook, format!("{time}.{event}").as_bytes()).unwrap();
            format!("t={time},v1=old,v1={mac}")
        };
        let header = signed(now());
        assert!(webhook(&mut db, &cfg, &signed(now() - 360), event.as_bytes()).is_err());
        assert!(webhook(&mut db, &cfg, &header, b"{}").is_err());
        assert_eq!(balance(&db, &cfg, "buyer").unwrap(), 0);
        for _ in 0..2 {
            assert_eq!(
                webhook(&mut db, &cfg, &header, event.as_bytes()).unwrap()["credited"],
                true
            );
        }
        settle(&mut db, &cfg, &payment).unwrap();
        assert_eq!(balance(&db, &cfg, "buyer").unwrap(), 100);
        cfg.mode = "live";
        assert_eq!(balance(&db, &cfg, "buyer").unwrap(), 0);
        cfg.mode = "local";
        assert_eq!(balance(&db, &cfg, "buyer").unwrap(), 0);
    }
}
