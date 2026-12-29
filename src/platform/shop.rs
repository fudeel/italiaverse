//! What Stripe sells. The products and prices in its dashboard are the only list there is: this
//! server reads them and never writes one. It also makes the webhook with which Stripe reports
//! payments, and asks again about orders of which it heard nothing.
use super::web::{Answer, Ask};
use super::*;
use std::sync::{
    LazyLock, RwLock,
    atomic::{AtomicBool, Ordering::Relaxed},
};

/// The interface that this server was written for. Stripe answers in the same way for as long
/// as it is asked for this one.
const VERSION: &str = "2026-12-16.endive";
/// Reads or, with fields, writes something at Stripe. `once` is a name for the request: the same
/// one twice is done once.
pub(super) fn stripe(
    cfg: &Config,
    method: &str,
    path: &str,
    fields: &[(String, String)],
    once: &str,
) -> Answer {
    let mut ask = Ask::new(method, format!("{}/v1/{path}", cfg.stripe))
        .header("Authorization", &format!("Bearer {}", cfg.secret))
        .header("Stripe-Version", VERSION);
    if !once.is_empty() {
        ask = ask.header("Idempotency-Key", once);
    }
    if !fields.is_empty() {
        ask = ask.form(fields);
    }
    ask.send()
}

/// A product that gives tokens, with its price.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub(super) struct Offer {
    /// The product at Stripe.
    pub code: String,
    pub price: String,
    pub name: String,
    pub coins: i64,
    pub cents: i64,
    pub currency: String,
}
#[derive(Clone, Default)]
pub(super) struct Shelf {
    pub offers: Vec<Offer>,
    /// Products that the game cannot sell, and why. Administrators read this.
    pub odd: Vec<(String, String)>,
    /// When Stripe last answered.
    pub at: i64,
}
static SHELF: LazyLock<RwLock<Shelf>> = LazyLock::new(Default::default);
/// A price or a product changed at Stripe.
static STALE: AtomicBool = AtomicBool::new(false);

pub(super) fn shelf() -> Shelf {
    SHELF.read().unwrap_or_else(|e| e.into_inner()).clone()
}
pub(super) fn stale() {
    STALE.store(true, Relaxed);
}
/// How many tokens a product gives: its field `tokens` at Stripe, or the number in a name such
/// as 10Token.
fn tokens(product: &Value) -> Option<i64> {
    let good = |n: &i64| (1..=1_000_000).contains(n);
    if let Some(text) = product["metadata"]["tokens"].as_str() {
        return text.trim().parse().ok().filter(good);
    }
    let name = product["name"].as_str()?.to_lowercase();
    if !["token", "getton"].iter().any(|word| name.contains(word)) {
        return None;
    }
    let mut numbers = name
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty());
    let one = numbers.next()?.parse().ok().filter(good);
    one.filter(|_| numbers.next().is_none())
}
/// Currencies with another number of decimals than two.
const WHOLE: &str = "bif clp djf gnf huf isk jpy kmf krw mga pyg rwf twd ugx vnd vuv xaf xof xpf bhd jod kwd omr tnd";
/// The smallest payment that Stripe takes. https://docs.stripe.com/currencies has the list.
fn least(currency: &str) -> i64 {
    match currency {
        "gbp" => 30,
        "aed" | "myr" | "pln" | "ron" => 200,
        "dkk" => 250,
        "nok" | "sek" => 300,
        "hkd" => 400,
        "mxn" | "thb" => 1000,
        "czk" => 1500,
        _ => 50,
    }
}
/// Turn the prices of Stripe, with their products, into what the store shows.
fn sort(prices: &[Value]) -> Shelf {
    let mut shelf = Shelf::default();
    let mut seen = vec![];
    for price in prices {
        let product = &price["product"];
        let Some(code) = product["id"].as_str() else {
            continue;
        };
        if product["active"] != true || seen.contains(&code) {
            continue;
        }
        seen.push(code);
        // The usual price of the product, or the newest one, which Stripe names first.
        let mut own = prices.iter().filter(|p| p["product"]["id"] == code);
        let usual = own.clone().find(|p| p["id"] == product["default_price"]);
        let Some(price) = usual.or_else(|| own.next()) else {
            continue;
        };
        let name = product["name"].as_str().unwrap_or(code).to_owned();
        let Some(coins) = tokens(product) else {
            let why = t!("shop.no_number_tokens");
            shelf.odd.push((name, why.into()));
            continue;
        };
        let currency = price["currency"].as_str().unwrap_or_default();
        let cents = price["unit_amount"].as_i64().unwrap_or(0);
        let plain = price["billing_scheme"] == "per_unit" && price["type"] == "one_time";
        if !plain || cents <= 0 || currency.len() != 3 || WHOLE.contains(currency) {
            shelf.odd.push((name, t!("shop.no_plain_price").into()));
            continue;
        }
        let least = least(currency);
        if cents < least {
            let least = format!("{:.2} {}", least as f64 / 100., currency.to_uppercase());
            shelf.odd.push((name, t!("shop.too_cheap", least)));
            continue;
        }
        shelf.offers.push(Offer {
            code: code.into(),
            price: price["id"].as_str().unwrap_or_default().into(),
            name,
            coins,
            cents,
            currency: currency.into(),
        });
    }
    shelf.offers.sort_by_key(|o| (o.coins, o.cents));
    shelf
}
/// Read the products of Stripe.
pub(super) fn refresh(cfg: &Config) -> Answer<Shelf> {
    let mut prices: Vec<Value> = vec![];
    let mut from = String::new();
    // More pages than anybody has prices for tokens.
    for _ in 0..10 {
        let path =
            format!("prices?active=true&type=one_time&limit=100&expand%5B%5D=data.product{from}");
        let v = stripe(cfg, "GET", &path, &[], "")?;
        prices.extend(v["data"].as_array().into_iter().flatten().cloned());
        let last = prices.last().and_then(|p| p["id"].as_str());
        match last {
            Some(id) if v["has_more"] == true => from = format!("&starting_after={id}"),
            _ => break,
        }
    }
    let mut shelf = language::coded(|| sort(&prices));
    shelf.at = now();
    *SHELF.write().unwrap_or_else(|e| e.into_inner()) = shelf.clone();
    Ok(shelf)
}
/// The products, not older than this many seconds if Stripe answers.
pub(super) fn fresh(cfg: &Config, age: i64) -> Shelf {
    let shelf = shelf();
    if STALE.swap(false, Relaxed) || now() - shelf.at > age {
        refresh(cfg).unwrap_or(shelf)
    } else {
        shelf
    }
}

/// What Stripe reports.
const EVENTS: [&str; 14] = [
    "checkout.session.completed",
    "checkout.session.async_payment_succeeded",
    "checkout.session.async_payment_failed",
    "checkout.session.expired",
    "payment_intent.payment_failed",
    "charge.refunded",
    "charge.dispute.created",
    "charge.dispute.closed",
    "product.created",
    "product.updated",
    "product.deleted",
    "price.created",
    "price.updated",
    "price.deleted",
];
const APP: &str = "risorgimento";
/// The webhook that the server made, with the secret that Stripe tells only once.
#[derive(serde::Serialize, serde::Deserialize)]
struct Hook {
    id: String,
    url: String,
    secret: String,
}
fn hook(db: &Connection) -> Result<Option<Hook>> {
    settings::read(db, "stripe_webhook")
}
/// What Stripe signs its reports with.
pub(super) fn signature(db: &Connection, cfg: &Config) -> Result<Option<String>> {
    if !cfg.webhook.is_empty() {
        return Ok(Some(cfg.webhook.clone()));
    }
    Ok(hook(db)?.map(|h| h.secret))
}
/// Make the webhook, unless it is there already. Returns whether there is one.
pub(super) fn listen(db: &Connection, cfg: &Config) -> Answer<bool> {
    if !cfg.webhook.is_empty() {
        return Ok(true);
    }
    // Stripe only reports to a public address.
    if cfg.public.is_none() && cfg.stripe.starts_with("https://") {
        return Ok(false);
    }
    let url = format!("{}/api/stripe/webhook", cfg.base);
    let all = stripe(cfg, "GET", "webhook_endpoints?limit=100", &[], "")?;
    let known = hook(db).ok().flatten().filter(|h| h.url == url);
    let mut old = vec![];
    for one in all["data"].as_array().into_iter().flatten() {
        if one["url"] != url.as_str() || one["metadata"]["app"] != APP {
            continue;
        }
        let events = one["enabled_events"].as_array();
        let hears = |e: &&str| events.is_some_and(|all| all.iter().any(|x| x == *e));
        let same = known.as_ref().is_some_and(|h| one["id"] == h.id.as_str());
        if same && one["status"] == "enabled" && EVENTS.iter().all(|e| hears(&e)) {
            return Ok(true);
        }
        old.push(one["id"].as_str().unwrap_or_default().to_owned());
    }
    let mut fields = vec![
        ("url".into(), url.clone()),
        ("api_version".into(), VERSION.into()),
        ("description".into(), "risorgimento game server".into()),
        ("metadata[app]".into(), APP.into()),
    ];
    for (k, event) in EVENTS.iter().enumerate() {
        fields.push((format!("enabled_events[{k}]"), (*event).to_owned()));
    }
    let new = stripe(cfg, "POST", "webhook_endpoints", &fields, "")?;
    let part = |k: &str| new[k].as_str().unwrap_or_default().to_owned();
    let made = Hook {
        id: part("id"),
        url,
        secret: part("secret"),
    };
    if settings::write(db, "stripe_webhook", &json!(made)).is_err() {
        return Ok(false);
    }
    // One with a lost secret would only repeat what the new one says.
    for id in old {
        stripe(cfg, "DELETE", &format!("webhook_endpoints/{id}"), &[], "")?;
    }
    println!("Stripe reports payments to {}", made.url);
    Ok(true)
}

/// Keep the products fresh, the webhook in place and no order forgotten.
pub(super) fn watch(cfg: Arc<Config>) {
    if !cfg.stripe() {
        return;
    }
    let mut db = open(&cfg).expect("Cannot open the database for Stripe");
    std::thread::spawn(move || {
        let (mut read, mut hooked, mut asked) = (0, 0, now());
        loop {
            let time = now();
            if time >= read || STALE.swap(false, Relaxed) {
                read = time + 600;
                match refresh(&cfg) {
                    Ok(shelf) => {
                        if shelf.offers.is_empty() {
                            eprintln!("Stripe has no product with tokens and a price.");
                        }
                    }
                    Err(e) => {
                        eprintln!("Stripe did not say what it sells: {e}");
                        read = time + 30;
                    }
                }
            }
            if time >= hooked {
                hooked = time + 6 * 3600;
                if let Err(e) = listen(&db, &cfg) {
                    eprintln!("Stripe has no webhook for this server: {e}");
                    hooked = time + 60;
                }
            }
            if time >= asked {
                asked = time + 300;
                let _ = billing::chase(&mut db, &cfg);
            }
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

#[test]
fn products_of_the_dashboard() {
    let product = |id: &str, name: &str, usual: Value| json!({"id":id,"name":name,"active":true,"metadata":{},"default_price":usual});
    let price = |id: &str, cents: i64, product: Value| {
        json!({"id":id,"unit_amount":cents,"currency":"eur","type":"one_time",
        "billing_scheme":"per_unit","product":product})
    };
    let ten = product("prod_10", "10Token", json!("price_b"));
    let mut hidden = product("prod_h", "20Token", json!("price_h"));
    hidden["active"] = json!(false);
    let mut named = product("prod_n", "Starter", json!("price_n"));
    named["metadata"] = json!({"tokens":"250"});
    let mut yen = price(
        "price_y",
        100,
        product("prod_y", "7 token", json!("price_y")),
    );
    yen["currency"] = json!("jpy");
    let shelf = sort(&[
        price("price_a", 999, ten.clone()),
        price("price_b", 899, ten),
        price("price_h", 100, hidden),
        price("price_1", 99, product("prod_1", "1Token", Value::Null)),
        price("price_n", 1999, named),
        price(
            "price_t",
            500,
            product("prod_t", "T-shirt", json!("price_t")),
        ),
        price(
            "price_m",
            500,
            product("prod_m", "5 Token + 1", json!("price_m")),
        ),
        yen,
        price("price_c", 49, product("prod_c", "2Token", json!("price_c"))),
    ]);
    let short: Vec<_> = shelf
        .offers
        .iter()
        .map(|o| (o.code.as_str(), o.price.as_str(), o.coins, o.cents))
        .collect();
    assert_eq!(
        short,
        [
            ("prod_1", "price_1", 1, 99),
            ("prod_10", "price_b", 10, 899),
            ("prod_n", "price_n", 250, 1999)
        ]
    );
    let odd: Vec<_> = shelf.odd.iter().map(|o| o.0.as_str()).collect();
    assert_eq!(odd, ["T-shirt", "5 Token + 1", "7 token", "2Token"]);
    for (name, n) in [
        ("100Token", Some(100)),
        ("50 gettoni", Some(50)),
        ("Un gettone", None),
        ("0 token", None),
        ("Pack 10", None),
    ] {
        assert_eq!(tokens(&json!({"name":name})), n, "{name}");
    }
    assert_eq!(
        tokens(&json!({"name":"10Token","metadata":{"tokens":"x"}})),
        None
    );
}
