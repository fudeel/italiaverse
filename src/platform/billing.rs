//! Server-priced Checkout. Both the return page and signed webhook use the
//! same settlement transaction. An order can credit its original buyer once.
use super::*;
use auth::User;
use std::{io::Write, process::Stdio};
use versalis::{
    catalog::{PRICES, known},
    game::MAX_FUNDS,
    tutorial::Lesson,
};

fn unavailable() -> Error {
    Error(
        503,
        t!("billing.payments_unavailable_check_purchase").into(),
    )
}
/// Purchases and boosts are in the ledger, corrections in the adjustments.
pub(super) fn balance(db: &Connection, cfg: &Config, id: &str) -> Result<i64> {
    Ok(db
        .prepare_cached(
            "SELECT (SELECT COALESCE(SUM(amount),0) FROM ledger WHERE account_id=?1 AND mode=?2)
            +(SELECT COALESCE(SUM(amount),0) FROM adjustments WHERE account_id=?1 AND mode=?2)",
        )?
        .query_row(params![id, cfg.wallet()], |r| r.get(0))?)
}
pub(super) fn history(db: &Connection, cfg: &Config, id: &str) -> Result<Value> {
    let mut stmt = db.prepare(
        "SELECT l.amount,l.description,l.created,c.title,p.cents,p.id,
            p.id IS NOT NULL AND (SELECT COALESCE(SUM(amount),0) FROM adjustments WHERE purchase_id=p.id)<0
        FROM ledger l LEFT JOIN campaigns c ON c.id=l.campaign_id LEFT JOIN purchases p ON p.id=l.purchase_id
        WHERE l.account_id=?1 AND l.mode=?2
        UNION ALL SELECT amount,reason,created,NULL,NULL,NULL,0 FROM adjustments WHERE account_id=?1 AND mode=?2
        ORDER BY 3 DESC,1 LIMIT 100",
    )?;
    let entries=stmt.query_map(params![id,cfg.wallet()],|r|Ok(json!({
        "amount":r.get::<_,i64>(0)?,"description":r.get::<_,String>(1)?,"created":r.get::<_,i64>(2)?,
        "campaign":r.get::<_,Option<String>>(3)?,"cents":r.get::<_,Option<i64>>(4)?,
        "purchase":r.get::<_,Option<String>>(5)?,"refunded":r.get::<_,bool>(6)?
    })))?.collect::<rusqlite::Result<Vec<_>>>()?;
    let mut stmt=db.prepare("SELECT p.id,p.coins FROM purchases p LEFT JOIN ledger l ON l.purchase_id=p.id
        WHERE p.account_id=?1 AND p.mode=?2 AND p.checkout IS NOT NULL AND l.id IS NULL AND p.created>?3 ORDER BY p.created DESC LIMIT 10")?;
    let pending = stmt
        .query_map(params![id, cfg.wallet(), now() - 86400], |r| {
            Ok(json!({"id":r.get::<_,String>(0)?,"coins":r.get::<_,i64>(1)?}))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(json!({"entries":entries,"pending":pending,"balance":balance(db,cfg,id)?}))
}
/// Give tokens to an account or take some back, never more than it has.
pub(super) fn adjust(
    tx: &rusqlite::Transaction,
    cfg: &Config,
    id: &str,
    amount: i64,
    reason: &str,
) -> Result<()> {
    if amount == 0 || amount.unsigned_abs() > 1_000_000 {
        return Err(Error::invalid(t!("billing.use_amount_from_1")));
    }
    if amount < 0 && balance(tx, cfg, id)? < -amount {
        return Err(Error::invalid(t!("billing.wallet_holds_fewer_tokens")));
    }
    let reason = reason.trim();
    if reason.chars().count() > 80 || reason.chars().any(char::is_control) {
        return Err(Error::invalid(t!("billing.keep_reason_under_80")));
    }
    let (kind, usual) = if amount > 0 {
        ("grant", t!("billing.gift_from_administrator"))
    } else {
        ("deduct", t!("billing.correction_by_administrator"))
    };
    let reason = if reason.is_empty() { usual } else { reason };
    tx.execute(
        "INSERT INTO adjustments(id,account_id,mode,amount,kind,reason,created) VALUES (?1,?2,?3,?4,?5,?6,?7)",
        params![crypto::random(), id, cfg.wallet(), amount, kind, reason, now()],
    )?;
    Ok(())
}
/// The tokens for a tutorial. The id is made of the account, the lesson and the wallet, so
/// nobody gets them twice. Returns how many came in now.
pub(super) fn reward(
    tx: &rusqlite::Transaction,
    cfg: &Config,
    id: &str,
    lesson: Lesson,
) -> Result<i64> {
    let tokens = PRICES.lesson;
    let once = format!("lesson:{id}:{}:{}", lesson.code(), cfg.wallet());
    if tokens == 0 {
        return Ok(0);
    }
    let new = tx.execute(
        "INSERT INTO adjustments(id,account_id,mode,amount,kind,reason,created) VALUES (?1,?2,?3,?4,'grant',?5,?6) ON CONFLICT DO NOTHING",
        params![once, id, cfg.wallet(), tokens, t!("tutorial.completed", lesson.title()), now()],
    )?;
    Ok(tokens * new as i64)
}
/// Take back the tokens of a paid order once, or restore them after a dispute was won.
fn reverse(tx: &rusqlite::Transaction, purchase: &str, kind: &str) -> Result<bool> {
    let taken: i64 = tx.query_row(
        "SELECT COALESCE(SUM(amount),0) FROM adjustments WHERE purchase_id=?1",
        [purchase],
        |r| r.get(0),
    )?;
    let back = kind == "restored";
    if (taken < 0) != back {
        return Ok(false);
    }
    let reason = match kind {
        "refund" => t!("billing.purchase_refunded"),
        "dispute" => t!("billing.payment_disputed"),
        _ => t!("billing.dispute_resolved"),
    };
    Ok(tx.execute(
        "INSERT INTO adjustments(id,account_id,mode,amount,kind,purchase_id,reason,created)
        SELECT ?1,account_id,mode,?2*amount,?3,purchase_id,?4,?5 FROM ledger WHERE purchase_id=?6
        ON CONFLICT(purchase_id,kind) DO NOTHING",
        params![
            crypto::random(),
            if back { 1 } else { -1 },
            kind,
            reason,
            now(),
            purchase
        ],
    )? == 1)
}
/// Refund an order in full. Stripe returns the money before the tokens leave the wallet.
pub(super) fn refund(db: &mut Connection, cfg: &Config, purchase: &str) -> Result<i64> {
    let (coins, intent, checkout): (i64, Option<String>, Option<String>) = db
        .query_row(
            "SELECT l.amount,y.intent,p.checkout FROM purchases p JOIN ledger l ON l.purchase_id=p.id
            LEFT JOIN payments y ON y.purchase_id=p.id WHERE p.id=?1 AND p.mode=?2
            AND (SELECT COALESCE(SUM(amount),0) FROM adjustments WHERE purchase_id=p.id)=0",
            params![purchase, cfg.wallet()],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
        .optional()?
        .ok_or_else(|| Error::invalid(t!("billing.purchase_cannot_be_refunded")))?;
    if cfg.wallet() != "local" {
        // Orders from before payments were recorded name only their Checkout session.
        let intent = match (intent, checkout) {
            (Some(id), _) => id,
            (None, Some(sid)) => {
                let session = stripe(cfg, &format!("checkout/sessions/{sid}"), None)?;
                reference(&session).ok_or_else(unavailable)?.to_owned()
            }
            _ => return Err(unavailable()),
        };
        let order = (
            format!("refund-{purchase}"),
            format!("payment_intent={intent}"),
        );
        let refund = stripe(cfg, "refunds", Some((&order.0, order.1)))?;
        if !matches!(refund["status"].as_str(), Some("succeeded" | "pending")) {
            return Err(Error(502, t!("billing.stripe_did_not_accept").into()));
        }
    }
    let tx = transaction(db)?;
    reverse(&tx, purchase, "refund")?;
    tx.commit()?;
    Ok(coins)
}
/// The payment of a Checkout session, by which Stripe names its refunds and disputes.
fn reference(v: &Value) -> Option<&str> {
    v["payment_intent"].as_str().filter(|s| {
        s.starts_with("pi_") && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    })
}
fn request_id(u: &User, cfg: &Config, v: &Value, category: &str) -> Result<String> {
    let nonce = field(v, "nonce")?;
    if nonce.len() != 32 || !nonce.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Error::invalid(t!("billing.invalid_request_id")));
    }
    Ok(crypto::digest(&format!(
        "{category}:{}:{}:{nonce}",
        cfg.wallet(),
        u.id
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
        return Err(Error::invalid(t!("billing.select_region_active_campaign")));
    }
    if exists(
        tx,
        "SELECT 1 FROM public_games WHERE campaign_id=?1 AND boosts=0",
        [id],
    )? {
        return Err(Error::invalid(t!("billing.tokens_cannot_be_spent")));
    }
    let boosts = settings::boosts(tx)?;
    let boost = boosts
        .iter()
        .find(|b| v["boost"] == b.code)
        .ok_or_else(|| Error::invalid(t!("billing.unknown_boost")))?;
    if balance(tx, cfg, &u.id)? < boost.cost {
        return Err(Error::invalid(t!("billing.you_need_more_tokens")));
    }
    let funds = &mut g.regions[g.region];
    if funds.gold > MAX_FUNDS - boost.gold || funds.power > MAX_FUNDS - boost.power {
        return Err(Error::invalid(t!("billing.reserves_full")));
    }
    funds.gold += boost.gold;
    funds.power += boost.power;
    g.network.regions[g.region].tokens += boost.tokens;
    g.record(
        "coins",
        t!(
            "billing.received",
            REGIONS[g.region],
            known(&boost.label),
            boost.gold + boost.power + boost.tokens,
            if boost.gold != 0 {
                t!("word.gold")
            } else if boost.tokens != 0 {
                t!("word.tokens")
            } else {
                t!("word.influence")
            }
        ),
        None,
    );
    tx.execute("INSERT INTO ledger(id,account_id,mode,amount,campaign_id,description,created) VALUES (?1,?2,?3,?4,?5,?6,?7)",
        params![key,u.id,cfg.wallet(),-boost.cost,id,boost.label,now()])?;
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
    let mut cmd = curl("https");
    cmd.args(["--config", "-"])
        .arg(format!("https://api.stripe.com/v1/{path}"))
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
pub(super) fn checkout(
    db: &mut Connection,
    cfg: &Config,
    u: &User,
    v: &Value,
    reader: &Language,
) -> Result<Value> {
    if !settings::store(db, cfg)? {
        return Err(unavailable());
    }
    let key = request_id(u, cfg, v, "purchase")?;
    let packs = settings::packs(db)?;
    let pack = packs
        .iter()
        .find(|p| v["pack"] == p.code)
        .ok_or_else(|| Error::invalid(t!("billing.unknown_pack")))?;
    let tx = transaction(db)?;
    tx.execute("INSERT INTO purchases(id,account_id,mode,coins,cents,created) VALUES (?1,?2,?3,?4,?5,?6) ON CONFLICT(id) DO NOTHING",
        params![key,u.id,cfg.mode,pack.coins,pack.cents,now()])?;
    if !exists(
        &tx,
        "SELECT 1 FROM purchases WHERE id=?1 AND coins=?2 AND cents=?3",
        params![key, pack.coins, pack.cents],
    )? {
        return Err(Error(409, t!("billing.order_details_changed_start").into()));
    }
    if cfg.mode == "local" {
        credit(&tx, &key, "local")?;
        tx.commit()?;
        return Ok(json!({"credited":true}));
    }
    tx.commit()?;
    let success = encode(&format!("{}/game/credits?order={key}", cfg.base));
    let cancel = encode(&format!("{}/game/credits?cancelled=1", cfg.base));
    // Stripe shows its page in the language of the browser, and this name on it.
    let product = t!("billing.product", pack.coins);
    let product = reader.read(&product);
    let form = format!(
        "mode=payment&client_reference_id={key}&success_url={success}&cancel_url={cancel}&line_items[0][quantity]=1&line_items[0][price_data][currency]=eur&line_items[0][price_data][unit_amount]={}&line_items[0][price_data][product_data][name]={}",
        pack.cents,
        encode(&product)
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
                t!("billing.simulated")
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
        return Err(Error::invalid(t!("billing.unexpected_payment_details")));
    }
    let key = field(session, "client_reference_id")?;
    let sid = field(session, "id")?;
    let cents = session["amount_total"]
        .as_i64()
        .ok_or_else(|| Error::invalid(t!("billing.missing_payment_amount")))?;
    if !exists(
        &tx,
        "SELECT 1 FROM purchases WHERE id=?1 AND checkout=?2 AND cents=?3 AND mode=?4",
        params![key, sid, cents, cfg.mode],
    )? {
        return Err(Error::invalid(t!("billing.unknown_payment")));
    }
    let paid = session["payment_status"] == "paid" && session["status"] == "complete";
    if paid {
        credit(&tx, key, cfg.mode)?;
        if let Some(intent) = reference(session) {
            tx.execute(
                "INSERT INTO payments(purchase_id,intent) VALUES (?1,?2) ON CONFLICT DO NOTHING",
                params![key, intent],
            )?;
        }
    }
    tx.commit()?;
    Ok(json!({"credited":paid}))
}
pub(super) fn confirm(db: &mut Connection, cfg: &Config, u: &User, v: &Value) -> Result<Value> {
    let sid:String=db.query_row("SELECT checkout FROM purchases WHERE id=?1 AND account_id=?2 AND mode=?3 AND checkout IS NOT NULL",
        params![field(v,"order")?,u.id,cfg.mode],|r|r.get(0)).optional()?.ok_or_else(||Error::invalid(t!("billing.unknown_checkout")))?;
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
    let invalid = || Error(400, t!("billing.invalid_webhook_signature").into());
    let parts = header.split(',').map(str::trim);
    let t = parts
        .clone()
        .find_map(|s| s.strip_prefix("t="))
        .ok_or_else(invalid)?;
    if now().abs_diff(t.parse().map_err(|_| invalid())?) > 300 {
        return Err(invalid());
    }
    let message = [t.as_bytes(), b".", bytes].concat();
    let mac = crypto::signature(&cfg.webhook, &message);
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
        Some(kind) => reversal(db, cfg, kind, &event["data"]["object"]),
        None => Ok(json!({})),
    }
}
/// Refunds made in the Stripe dashboard and disputes opened by a bank.
fn reversal(db: &mut Connection, cfg: &Config, event: &str, v: &Value) -> Result<Value> {
    let kind = match event {
        "charge.refunded" if v["refunded"] == true => "refund",
        "charge.dispute.created" => "dispute",
        "charge.dispute.closed" if v["status"] == "won" => "restored",
        _ => return Ok(json!({})),
    };
    if v["livemode"] != (cfg.mode == "live") {
        return Err(Error::invalid(t!("billing.unexpected_payment_details")));
    }
    let Some(intent) = reference(v) else {
        return Ok(json!({}));
    };
    let tx = transaction(db)?;
    let order: Option<(String, String)> = tx
        .query_row(
            "SELECT p.id,p.account_id FROM payments y JOIN purchases p ON p.id=y.purchase_id
            WHERE y.intent=?1 AND p.mode=?2",
            params![intent, cfg.mode],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let Some((purchase, account)) = order else {
        return Ok(json!({}));
    };
    let changed = reverse(&tx, &purchase, kind)?;
    if changed {
        let about = audit::About {
            user: Some(&account),
            ..Default::default()
        };
        audit::note(&tx, "Stripe", about, kind, t!("billing.reported_by_stripe"))?;
    }
    tx.commit()?;
    Ok(json!({"changed":changed}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signed_payments_are_exact_idempotent_and_isolated() {
        let mut db = Connection::open_in_memory().unwrap();
        migrate(&db).unwrap();
        db.execute_batch("INSERT INTO accounts(id,email,name,password_hash,created) VALUES('buyer','a@example.invalid','Ada','x',1);
            INSERT INTO purchases VALUES('order','buyer','test',100,199,'cs_test_checkout',2);").unwrap();
        let mut cfg = Config {
            db: Default::default(),
            public: None,
            base: String::new(),
            mode: "test",
            secret: String::new(),
            webhook: "whsec_sample".into(),
            weather: String::new(),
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
            let mac = crypto::signature(&cfg.webhook, format!("{time}.{event}").as_bytes());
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
        payment["payment_intent"] = json!("pi_sample");
        settle(&mut db, &cfg, &payment).unwrap();
        assert_eq!(balance(&db, &cfg, "buyer").unwrap(), 100);

        // Refunds and disputes take the tokens back once, even after the player spent some.
        let send = |db: &mut Connection, kind: &str, object: Value| {
            let event = json!({"type":kind,"data":{"object":object}}).to_string();
            let time = now();
            let mac = crypto::signature(&cfg.webhook, format!("{time}.{event}").as_bytes());
            webhook(db, &cfg, &format!("t={time},v1={mac}"), event.as_bytes())
        };
        let charge = |full: bool, live: bool| json!({"payment_intent":"pi_sample","refunded":full,"livemode":live});
        assert!(send(&mut db, "charge.refunded", charge(true, true)).is_err());
        send(&mut db, "charge.refunded", charge(false, false)).unwrap();
        let other = json!({"payment_intent":"pi_other","refunded":true,"livemode":false});
        send(&mut db, "charge.refunded", other).unwrap();
        assert_eq!(balance(&db, &cfg, "buyer").unwrap(), 100);
        let dispute =
            |status| json!({"payment_intent":"pi_sample","livemode":false,"status":status});
        send(&mut db, "charge.dispute.created", dispute("needs_response")).unwrap();
        send(&mut db, "charge.refunded", charge(true, false)).unwrap();
        assert_eq!(balance(&db, &cfg, "buyer").unwrap(), 0);
        send(&mut db, "charge.dispute.closed", dispute("lost")).unwrap();
        assert_eq!(balance(&db, &cfg, "buyer").unwrap(), 0);
        for _ in 0..2 {
            send(&mut db, "charge.dispute.closed", dispute("won")).unwrap();
        }
        assert_eq!(balance(&db, &cfg, "buyer").unwrap(), 100);
        for _ in 0..2 {
            send(&mut db, "charge.refunded", charge(true, false)).unwrap();
        }
        assert_eq!(balance(&db, &cfg, "buyer").unwrap(), 0);
        let wallet = history(&db, &cfg, "buyer").unwrap();
        assert_eq!(wallet["entries"].as_array().unwrap().len(), 4);
        assert!(refund(&mut db, &cfg, "order").is_err());

        let tx = transaction(&mut db).unwrap();
        adjust(&tx, &cfg, "buyer", 40, "").unwrap();
        assert!(adjust(&tx, &cfg, "buyer", -41, "").is_err());
        adjust(&tx, &cfg, "buyer", -15, "Typo").unwrap();
        tx.commit().unwrap();
        assert_eq!(balance(&db, &cfg, "buyer").unwrap(), 25);
        cfg.mode = "live";
        assert_eq!(balance(&db, &cfg, "buyer").unwrap(), 0);
        cfg.mode = "local";
        assert_eq!(balance(&db, &cfg, "buyer").unwrap(), 0);
    }

    #[test]
    fn a_live_store_opens_only_with_its_operator_and_terms() {
        let db = Connection::open_in_memory().unwrap();
        migrate(&db).unwrap();
        let mut cfg = Config {
            db: Default::default(),
            public: Some("https://play.example.org".into()),
            base: String::new(),
            mode: "live",
            secret: String::new(),
            webhook: String::new(),
            weather: String::new(),
        };
        let open = json!({"store":true});
        assert!(!settings::store(&db, &cfg).unwrap());
        assert!(settings::change(&db, &cfg, &open).is_err());
        let links = json!({"terms":"https://example.org/terms","support":"help@example.org"});
        settings::change(&db, &cfg, &links).unwrap();
        assert!(settings::change(&db, &cfg, &open).is_err());
        let who = json!({"operator":{"name":"Ada","address":"Via Prova 1, Lugano","number":"",
            "host":"Example, Germany","delegate":""}});
        settings::change(&db, &cfg, &who).unwrap();
        settings::change(&db, &cfg, &open).unwrap();
        assert!(settings::store(&db, &cfg).unwrap());
        // Without keys there is no store, but gifts still have a wallet to go to.
        cfg.mode = "disabled";
        assert!(!settings::store(&db, &cfg).unwrap());
        assert_eq!(cfg.wallet(), "live");
        for bad in [
            json!({"terms":"javascript:alert(1)"}),
            json!({"operator":{"name":"Ada"}}),
            json!({"packs":[]}),
            json!({"packs":[{"code":"a","coins":0,"cents":199}]}),
            json!({"packs":[{"code":"a","coins":5,"cents":10}]}),
            json!({"boosts":[{"code":"a","label":"<b>","cost":5,"gold":5,"power":0}]}),
            json!({"boosts":[{"code":"a","label":"Both","cost":5,"gold":5,"power":5}]}),
            json!({"signups":"no"}),
            json!({}),
        ] {
            assert!(settings::change(&db, &cfg, &bad).is_err());
        }
        let packs = json!({"packs":[{"code":"starter","coins":120,"cents":249}]});
        settings::change(&db, &cfg, &packs).unwrap();
        assert_eq!(settings::packs(&db).unwrap()[0].coins, 120);
    }
}
