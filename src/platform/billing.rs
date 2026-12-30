//! Buying tokens on the page of Stripe. The return page, the signed webhook and the server's own
//! question use the same settlement transaction. An order can credit its original buyer once.
use super::*;
use auth::User;
use shop::stripe;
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
            p.id IS NOT NULL AND (SELECT COALESCE(SUM(amount),0) FROM adjustments WHERE purchase_id=p.id)<0,
            COALESCE(o.currency,'eur')
        FROM ledger l LEFT JOIN campaigns c ON c.id=l.campaign_id LEFT JOIN purchases p ON p.id=l.purchase_id
        LEFT JOIN orders o ON o.purchase_id=p.id WHERE l.account_id=?1 AND l.mode=?2
        UNION ALL SELECT amount,reason,created,NULL,NULL,NULL,0,'' FROM adjustments WHERE account_id=?1 AND mode=?2
        ORDER BY 3 DESC,1 LIMIT 100",
    )?;
    let entries=stmt.query_map(params![id,cfg.wallet()],|r|Ok(json!({
        "amount":r.get::<_,i64>(0)?,"description":r.get::<_,String>(1)?,"created":r.get::<_,i64>(2)?,
        "campaign":r.get::<_,Option<String>>(3)?,"cents":r.get::<_,Option<i64>>(4)?,
        "purchase":r.get::<_,Option<String>>(5)?,"refunded":r.get::<_,bool>(6)?,"currency":r.get::<_,String>(7)?
    })))?.collect::<rusqlite::Result<Vec<_>>>()?;
    let mut stmt=db.prepare("SELECT p.id,p.coins,COALESCE(o.status,'open') FROM purchases p LEFT JOIN ledger l ON l.purchase_id=p.id
        LEFT JOIN orders o ON o.purchase_id=p.id WHERE p.account_id=?1 AND p.mode=?2 AND p.checkout IS NOT NULL AND l.id IS NULL
        AND COALESCE(o.status,'open') IN ('open','failed') AND p.created>?3 ORDER BY p.created DESC LIMIT 10")?;
    let pending = stmt
        .query_map(params![id, cfg.wallet(), now() - 86400], |r| {
            Ok(json!({"id":r.get::<_,String>(0)?,"coins":r.get::<_,i64>(1)?,"status":r.get::<_,String>(2)?}))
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
    let changed = tx.execute(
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
    )? == 1;
    if changed {
        let status = match kind {
            "refund" => "refunded",
            "dispute" => "disputed",
            _ => "paid",
        };
        mark(tx, purchase, status, "")?;
    }
    Ok(changed)
}
/// Write down how an order went. `only` names the states that this one may replace, or any.
fn mark(tx: &Connection, purchase: &str, status: &str, only: &str) -> Result<()> {
    let changed = tx.execute(
        "INSERT INTO orders(purchase_id,product,price,currency,status,updated) VALUES (?1,'','','eur',?2,?3)
        ON CONFLICT(purchase_id) DO UPDATE SET status=excluded.status,updated=excluded.updated
        WHERE orders.status<>excluded.status AND (?4='' OR INSTR(?4,orders.status)>0)",
        params![purchase, status, now(), only],
    )?;
    // Firestore holds the money that moved, not every visit to the store.
    if changed > 0 && matches!(status, "paid" | "refunded" | "disputed") {
        mirror::touch(tx, "payment", purchase, "")?;
    }
    Ok(())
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
                let session = session(cfg, &sid)?;
                reference(&session).ok_or_else(unavailable)?.to_owned()
            }
            _ => return Err(unavailable()),
        };
        let once = format!("refund-{purchase}");
        let fields = [("payment_intent".into(), intent)];
        let refund = stripe(cfg, "POST", "refunds", &fields, &once).map_err(refused)?;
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

/// What a player reads when Stripe refuses something. The reason is for the console.
fn refused(e: web::Refusal) -> Error {
    eprintln!("Stripe refused a request: {e}");
    unavailable()
}
/// The same before anybody paid. An administrator reads the reason on the page as well.
fn not_begun(e: web::Refusal, u: &User) -> Error {
    let why = e.to_string();
    eprintln!("Stripe refused a purchase: {why}");
    let mut text = t!("billing.purchase_did_not_begin").to_owned();
    if u.admin {
        text += " ";
        text += &t!("billing.stripe_says", why);
    }
    Error(503, text)
}
fn session(cfg: &Config, sid: &str) -> Result<Value> {
    stripe(cfg, "GET", &format!("checkout/sessions/{sid}"), &[], "").map_err(refused)
}
/// Only a player who gets our emails can buy, so a lost password never costs them their tokens.
/// A server without Firebase cannot send any, and sells nothing for real money.
fn reachable(db: &Connection, cfg: &Config, u: &User, language: &str) -> Result<()> {
    if cfg.firebase.is_none() || u.verified {
        return Ok(());
    }
    // They may have opened the link a moment ago.
    if members::verify(db, cfg, u, &Value::Null, language)?["verified"] == true {
        return Ok(());
    }
    Err(Error(403, t!("billing.verify_email_first").into()))
}
/// Who buys what, on the payment itself, so that a question of a bank finds its answer at
/// Stripe alone.
fn facts(
    db: &Connection,
    cfg: &Config,
    u: &User,
    key: &str,
    o: &shop::Offer,
) -> Result<Vec<(&'static str, String)>> {
    let uid = members::uid(db, &u.id)?.unwrap_or_default();
    let yes = |b: bool| if b { "yes" } else { "no" };
    Ok(vec![
        ("order", key.into()),
        ("uid", uid),
        ("account", u.id.clone()),
        ("username", u.name.clone()),
        ("email", u.email.clone()),
        (
            "email_verified",
            yes(u.verified || cfg.firebase.is_some()).into(),
        ),
        ("google_account", yes(u.google).into()),
        ("registered", firebase::moment(u.created)),
        ("product", o.name.clone()),
        ("product_id", o.code.clone()),
        ("price_id", o.price.clone()),
        ("tokens", o.coins.to_string()),
        ("site", cfg.base.clone()),
    ])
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
    if cfg.mode == "local" {
        let packs = settings::packs(db)?;
        let pack = packs
            .iter()
            .find(|p| v["pack"] == p.code)
            .ok_or_else(|| Error::invalid(t!("billing.unknown_pack")))?;
        let tx = transaction(db)?;
        order(&tx, cfg, u, &key, (pack.coins, pack.cents))?;
        credit(&tx, &key, "local")?;
        tx.commit()?;
        return Ok(json!({"credited":true,"status":"paid","coins":pack.coins}));
    }
    reachable(db, cfg, u, &reader.code)?;
    // The price may have changed at Stripe since the player saw it.
    let shelf = shop::fresh(cfg, 60);
    let offer = shelf.offers.iter().find(|o| v["pack"] == o.code.as_str());
    let offer = offer.ok_or_else(|| Error::invalid(t!("billing.unknown_pack")))?;
    if v["price"] != offer.price.as_str() {
        return Err(changed());
    }
    let tx = transaction(db)?;
    order(&tx, cfg, u, &key, (offer.coins, offer.cents))?;
    tx.execute(
        "INSERT INTO orders(purchase_id,product,price,currency,status,updated) VALUES (?1,?2,?3,?4,'open',?5) ON CONFLICT DO NOTHING",
        params![key, offer.code, offer.price, offer.currency, now()],
    )?;
    tx.commit()?;
    let page = format!("{}/game/credits?order={key}", cfg.base);
    // A language that somebody added to the game may be one that Stripe does not speak.
    let spoken = [
        "it", "en", "de", "fr", "es", "pt", "nl", "pl", "ro", "sl", "hr",
    ];
    let locale = spoken.into_iter().find(|&l| l == reader.code);
    let locale = locale.unwrap_or("auto");
    let mut fields: Vec<(String, String)> = [
        ("mode", "payment".to_owned()),
        ("client_reference_id", key.clone()),
        ("success_url", page.clone()),
        ("cancel_url", format!("{page}&cancelled=1")),
        ("line_items[0][price]", offer.price.clone()),
        ("line_items[0][quantity]", "1".into()),
        // Nothing here about taxes or other currencies. The owner decides about them in the
        // dashboard, and with Managed Payments on Stripe refuses a request that differs.
        ("locale", locale.into()),
    ]
    .map(|(k, v)| (k.to_owned(), v))
    .into();
    if u.email.contains('@') {
        fields.push(("customer_email".into(), u.email.clone()));
    }
    let what = t!("billing.product", offer.coins);
    let about = format!("{} · {} · {}", reader.read(&what), u.name, u.email);
    fields.push(("payment_intent_data[description]".into(), about));
    for (name, value) in facts(db, cfg, u, &key, offer)? {
        fields.push((
            format!("payment_intent_data[metadata][{name}]"),
            value.clone(),
        ));
        fields.push((format!("metadata[{name}]"), value));
    }
    let response =
        stripe(cfg, "POST", "checkout/sessions", &fields, &key).map_err(|e| not_begun(e, u))?;
    let url = field(&response, "url")?;
    let checkout = field(&response, "id")?;
    if !url.starts_with("http")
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
fn changed() -> Error {
    Error(409, t!("billing.order_details_changed_start").into())
}
/// Write an order down. The same request twice is one order.
fn order(
    tx: &rusqlite::Transaction,
    cfg: &Config,
    u: &User,
    key: &str,
    (coins, cents): (i64, i64),
) -> Result<()> {
    tx.execute(
        "INSERT INTO purchases(id,account_id,mode,coins,cents,created) VALUES (?1,?2,?3,?4,?5,?6) ON CONFLICT(id) DO NOTHING",
        params![key, u.id, cfg.mode, coins, cents, now()],
    )?;
    if exists(
        tx,
        "SELECT 1 FROM purchases WHERE id=?1 AND coins=?2 AND cents=?3",
        params![key, coins, cents],
    )? {
        Ok(())
    } else {
        Err(changed())
    }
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
/// Bring an order to the state that Stripe describes. Tokens come in here and nowhere else.
fn settle(db: &mut Connection, cfg: &Config, session: &Value) -> Result<Value> {
    let tx = transaction(db)?;
    if !cfg.stripe() || session["mode"] != "payment" || session["livemode"] != (cfg.mode == "live")
    {
        return Err(Error::invalid(t!("billing.unexpected_payment_details")));
    }
    let key = field(session, "client_reference_id")?;
    let sid = field(session, "id")?;
    let cents = session["amount_total"]
        .as_i64()
        .ok_or_else(|| Error::invalid(t!("billing.missing_payment_amount")))?;
    // Stripe can add a tax to the price. It never comes to less than what the player saw.
    let price = session["amount_subtotal"]
        .as_i64()
        .filter(|price| *price < cents)
        .unwrap_or(cents);
    let coins: i64 = tx
        .query_row(
            "SELECT p.coins FROM purchases p LEFT JOIN orders o ON o.purchase_id=p.id
            WHERE p.id=?1 AND p.checkout=?2 AND p.cents IN (?3,?6) AND p.mode=?4 AND COALESCE(o.currency,'eur')=?5",
            params![key, sid, cents, cfg.mode, session["currency"].as_str(), price],
            |r| r.get(0),
        )
        .optional()?
        .ok_or_else(|| Error::invalid(t!("billing.unknown_payment")))?;
    let paid = session["payment_status"] == "paid" && session["status"] == "complete";
    if paid {
        credit(&tx, key, cfg.mode)?;
        if let Some(intent) = reference(session) {
            tx.execute(
                "INSERT INTO payments(purchase_id,intent) VALUES (?1,?2) ON CONFLICT DO NOTHING",
                params![key, intent],
            )?;
        }
        mark(&tx, key, "paid", "open failed cancelled expired")?;
    } else if session["status"] == "expired" {
        mark(&tx, key, "expired", "open failed")?;
    }
    let status: String = tx
        .query_row(
            "SELECT status FROM orders WHERE purchase_id=?1",
            [key],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or_else(|| "open".into());
    tx.commit()?;
    // Complete without the money: a bank takes its time, such as for a transfer.
    let slow = !paid && session["status"] == "complete" && status == "open";
    Ok(json!({"credited":paid,"status":status,"slow":slow,"coins":coins}))
}
/// The player is back from the page of Stripe, or gave up there.
pub(super) fn confirm(db: &mut Connection, cfg: &Config, u: &User, v: &Value) -> Result<Value> {
    let key = field(v, "order")?;
    let sid:String=db.query_row("SELECT checkout FROM purchases WHERE id=?1 AND account_id=?2 AND mode=?3 AND checkout IS NOT NULL",
        params![key,u.id,cfg.mode],|r|r.get(0)).optional()?.ok_or_else(||Error::invalid(t!("billing.unknown_checkout")))?;
    let mut now = session(cfg, &sid)?;
    // Whoever gives up after a card was refused reads that it was refused.
    let failed = exists(
        db,
        "SELECT 1 FROM orders WHERE purchase_id=?1 AND status='failed'",
        [key],
    )?;
    if v["cancel"] == true && now["status"] == "open" {
        // Nobody can pay this order later by mistake.
        let end = format!("checkout/sessions/{sid}/expire");
        now = match stripe(cfg, "POST", &end, &[], "") {
            Ok(ended) => ended,
            // The payment went through in the meantime.
            Err(_) => session(cfg, &sid)?,
        };
        if now["status"] == "expired" {
            mark(db, key, "cancelled", "open failed expired")?;
        }
    }
    let mut result = settle(db, cfg, &now)?;
    if failed && result["status"] == "cancelled" {
        result["status"] = json!("failed");
    }
    Ok(result)
}
/// Ask Stripe about orders of which it never said how they ended.
pub(super) fn chase(db: &mut Connection, cfg: &Config) -> Result<()> {
    let open: Vec<String> = db
        .prepare(
            "SELECT p.checkout FROM orders o JOIN purchases p ON p.id=o.purchase_id WHERE o.status IN ('open','failed')
            AND p.mode=?1 AND p.checkout IS NOT NULL AND p.created BETWEEN ?2 AND ?3 ORDER BY p.created LIMIT 50",
        )?
        .query_map(params![cfg.mode, now() - 7 * 86400, now() - 300], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for sid in open {
        // One order that Stripe no longer knows must not hold up the others.
        match stripe(cfg, "GET", &format!("checkout/sessions/{sid}"), &[], "") {
            Err(e) if e.status == 0 => break,
            Err(e) => eprintln!("Stripe does not tell about an order: {e}"),
            Ok(session) => {
                settle(db, cfg, &session)?;
            }
        }
    }
    Ok(())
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
    let secret = shop::signature(db, cfg)?.ok_or_else(unavailable)?;
    let mac = crypto::signature(&secret, &message);
    if !parts
        .filter_map(|s| s.strip_prefix("v1="))
        .any(|s| crypto::equal(s, &mac))
    {
        return Err(invalid());
    }
    let event: Value = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    let kind = event["type"].as_str().unwrap_or_default();
    let object = &event["data"]["object"];
    match kind {
        _ if kind.starts_with("product.") || kind.starts_with("price.") => {
            shop::stale();
            Ok(json!({}))
        }
        // The same Stripe account can sell other things, which are not for this server.
        _ if kind.starts_with("checkout.session.") => {
            let sid = object["id"].as_str();
            if !exists(db, "SELECT 1 FROM purchases WHERE checkout=?1", [sid])? {
                return Ok(json!({}));
            }
            if kind == "checkout.session.async_payment_failed" {
                failed(db, cfg, object, &object["client_reference_id"])?;
            }
            settle(db, cfg, object)
        }
        "payment_intent.payment_failed" => {
            failed(db, cfg, object, &object["metadata"]["order"])?;
            Ok(json!({}))
        }
        _ => reversal(db, cfg, kind, object),
    }
}
/// A card or a bank said no. The player can still try again on the page of Stripe.
fn failed(db: &Connection, cfg: &Config, object: &Value, order: &Value) -> Result<()> {
    let ours = "SELECT 1 FROM purchases WHERE id=?1 AND mode=?2";
    let Some(key) = order.as_str() else {
        return Ok(());
    };
    if object["livemode"] == (cfg.mode == "live") && exists(db, ours, params![key, cfg.mode])? {
        mark(db, key, "failed", "open")?;
    }
    Ok(())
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
            mode: "test",
            webhook: "whsec_sample".into(),
            ..Default::default()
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
        // A tax on top of the price is fine, a discount that nobody gave is not.
        for (subtotal, total, fine) in [(199, 215, true), (199, 150, false), (150, 215, false)] {
            let mut taxed = payment.clone();
            taxed["payment_status"] = json!("unpaid");
            (taxed["amount_subtotal"], taxed["amount_total"]) = (json!(subtotal), json!(total));
            assert_eq!(settle(&mut db, &cfg, &taxed).is_ok(), fine);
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
            public: Some("https://play.example.org".into()),
            mode: "live",
            ..Default::default()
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
        // Only Firebase knows whether the address of a buyer is theirs.
        assert!(settings::change(&db, &cfg, &open).is_err());
        cfg.firebase = Some(firebase::sample().0);
        settings::change(&db, &cfg, &open).unwrap();
        assert!(settings::store(&db, &cfg).unwrap());
        let packs = json!({"packs":[{"code":"starter","coins":120,"cents":249}]});
        assert!(settings::change(&db, &cfg, &packs).is_err());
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
        settings::change(&db, &cfg, &packs).unwrap();
        assert_eq!(settings::packs(&db).unwrap()[0].coins, 120);
    }
}
