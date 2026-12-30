//! What an administrator can change without a restart: the store, the sign-ups and the notice
//! that every player sees. Each setting is one JSON value, and one that is missing or was
//! never saved falls back to `data/prices.json` and the defaults here.
use super::*;
use versalis::catalog::{Boost, PRICES, Pack};

pub(super) fn read<T: serde::de::DeserializeOwned>(
    db: &Connection,
    name: &str,
) -> Result<Option<T>> {
    let text: Option<String> = db
        .prepare_cached("SELECT value FROM settings WHERE name=?1")?
        .query_row([name], |r| r.get(0))
        .optional()?;
    Ok(text.and_then(|s| serde_json::from_str(&s).ok()))
}
pub(super) fn write(db: &Connection, name: &str, value: &Value) -> Result<()> {
    db.execute(
        "INSERT INTO settings(name,value) VALUES (?1,?2) ON CONFLICT(name) DO UPDATE SET value=excluded.value",
        params![name, value.to_string()],
    )?;
    Ok(())
}
/// The packs of the simulated store. With Stripe its products take their place.
pub(super) fn packs(db: &Connection) -> Result<Vec<Pack>> {
    Ok(read(db, "packs")?.unwrap_or_else(|| PRICES.packs.clone()))
}
pub(super) fn boosts(db: &Connection) -> Result<Vec<Boost>> {
    Ok(read(db, "boosts")?.unwrap_or_else(|| PRICES.boosts.clone()))
}
/// What the store offers right now.
pub(super) fn offers(db: &Connection, cfg: &Config) -> Result<Value> {
    if cfg.stripe() {
        return Ok(json!(shop::shelf().offers));
    }
    let mut all = json!(packs(db)?);
    for pack in all.as_array_mut().into_iter().flatten() {
        pack["currency"] = json!("eur");
    }
    Ok(all)
}
/// Whether players can buy tokens. Real money stays off until an administrator opens the store,
/// and without Firebase, which verifies the addresses of the buyers.
pub(super) fn store(db: &Connection, cfg: &Config) -> Result<bool> {
    let able = match cfg.mode {
        "disabled" => false,
        "live" => cfg.firebase.is_some(),
        _ => true,
    };
    Ok(able && read(db, shop(cfg))?.unwrap_or(cfg.mode != "live"))
}
/// A store that was open for tests does not open by itself for real money.
fn shop(cfg: &Config) -> &'static str {
    if cfg.mode == "live" {
        "store_live"
    } else {
        "store"
    }
}
pub(super) fn signups(db: &Connection) -> Result<bool> {
    Ok(read(db, "signups")?.unwrap_or(true))
}
fn text(db: &Connection, name: &str) -> Result<String> {
    Ok(read(db, name)?.unwrap_or_default())
}
/// Where the weather service can write to whoever runs this server. Only that service sees it.
pub(super) fn contact(db: &Connection) -> Result<String> {
    text(db, "weather_contact")
}
/// Who runs the site: the name, the postal address, the number in the register of companies or
/// for VAT, who hosts the server in which country, and who stands for them in the EU. The home
/// page and the privacy policy show it.
const OPERATOR: [&str; 5] = ["name", "address", "number", "host", "delegate"];
fn operator(db: &Connection) -> Result<Value> {
    Ok(read(db, "operator")?.unwrap_or_else(|| json!({})))
}
/// Whether visitors can read who is responsible for their data, and where to write.
fn identified(db: &Connection) -> Result<bool> {
    let o = operator(db)?;
    let known = |k: &str| o[k].as_str().is_some_and(|s| !s.is_empty());
    Ok(["name", "address", "host"].into_iter().all(known) && !text(db, "support")?.is_empty())
}
/// The part every visitor may read.
pub(super) fn public(db: &Connection, cfg: &Config) -> Result<Value> {
    Ok(json!({
        "packs":offers(db,cfg)?,"boosts":boosts(db)?,"store":store(db,cfg)?,"signups":signups(db)?,
        "notice":text(db,"notice")?,"terms":text(db,"terms")?,"support":text(db,"support")?,
        "operator":operator(db)?,"identified":identified(db)?
    }))
}

fn flag(v: &Value, k: &str) -> Result<bool> {
    v[k].as_bool()
        .ok_or_else(|| Error::invalid(t!("word.missing", k)))
}
fn code(s: &str) -> bool {
    (1..=24).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'_')
}
fn unique<'a>(mut codes: impl Iterator<Item = &'a str>) -> bool {
    let mut seen = std::collections::BTreeSet::new();
    codes.all(|c| code(c) && seen.insert(c))
}
/// Save the settings named in the request and return what changed, for the activity log.
pub(super) fn change(db: &Connection, cfg: &Config, v: &Value) -> Result<String> {
    let mut changed = vec![];
    if v["store"] == true && cfg.mode == "live" {
        if cfg.firebase.is_none() {
            return Err(Error::invalid(t!("settings.needs_firebase")));
        }
        for (known, what) in [
            (identified(db)?, t!("settings.who_runs_site")),
            (!text(db, "terms")?.is_empty(), t!("settings.link_terms")),
        ] {
            if !known {
                return Err(Error::invalid(t!("settings.save_before_you_sell", what)));
            }
        }
    }
    let labels = [t!("settings.store"), t!("settings.signups")];
    for (name, label) in ["store", "signups"].into_iter().zip(labels) {
        if !v[name].is_null() {
            let on = flag(v, name)?;
            let place = if name == "store" { shop(cfg) } else { name };
            write(db, place, &json!(on))?;
            changed.push(if on {
                t!("settings.opened", label)
            } else {
                t!("settings.closed", label)
            });
        }
    }
    if !v["notice"].is_null() {
        let s = field(v, "notice")?.trim();
        if s.chars().count() > 160 || s.chars().any(char::is_control) {
            return Err(Error::invalid(t!("settings.keep_announcement_under_160")));
        }
        write(db, "notice", &json!(s))?;
        changed.push(t!("settings.announcement").into());
    }
    if !v["terms"].is_null() {
        let s = field(v, "terms")?.trim();
        if !s.is_empty()
            && (!s.starts_with("https://") || s.len() > 300 || s.contains(char::is_whitespace))
        {
            return Err(Error::invalid(t!("settings.use_full_https_address")));
        }
        write(db, "terms", &json!(s))?;
        changed.push(t!("settings.terms_link").into());
    }
    if !v["operator"].is_null() {
        let mut all = serde_json::Map::new();
        for k in OPERATOR {
            let s = field(&v["operator"], k)?.trim();
            if s.chars().count() > 200 || s.chars().any(char::is_control) {
                return Err(Error::invalid(t!("settings.keep_details_under_200")));
            }
            all.insert(k.into(), json!(s));
        }
        write(db, "operator", &json!(all))?;
        changed.push(t!("settings.who_runs_site").into());
    }
    if !v["support"].is_null() {
        let empty = field(v, "support")?.trim().is_empty();
        let s = if empty {
            String::new()
        } else {
            auth::email(&json!({"email":v["support"]}))?
        };
        write(db, "support", &json!(s))?;
        changed.push(t!("settings.support").into());
    }
    if !v["weather_contact"].is_null() {
        let s = field(v, "weather_contact")?.trim();
        let site = s.starts_with("https://") && s.len() <= 120;
        let s = if s.is_empty() || site && s.bytes().all(|b| b.is_ascii_graphic()) {
            s.to_owned()
        } else {
            auth::email(&json!({"email":s}))?
        };
        write(db, "weather_contact", &json!(s))?;
        changed.push(t!("settings.weather_contact").into());
    }
    if !v["packs"].is_null() {
        if cfg.stripe() {
            return Err(Error::invalid(t!("settings.packs_from_stripe")));
        }
        let mut list: Vec<Pack> = serde_json::from_value(v["packs"].clone())
            .map_err(|_| Error::invalid(t!("settings.fill_every_token_pack")))?;
        if !(1..=6).contains(&list.len())
            || !unique(list.iter().map(|p| p.code.as_str()))
            // Stripe refuses euro payments below 50 cents.
            || !list.iter().all(|p| {
                (1..=1_000_000).contains(&p.coins) && (50..=1_000_000).contains(&p.cents)
            })
        {
            return Err(Error::invalid(t!("settings.use_1_6_packs")));
        }
        list.sort_by_key(|p| p.coins);
        write(db, "packs", &json!(list))?;
        changed.push(t!("settings.token_packs").into());
    }
    if !v["boosts"].is_null() {
        let mut list: Vec<Boost> = serde_json::from_value(v["boosts"].clone())
            .map_err(|_| Error::invalid(t!("settings.fill_every_boost")))?;
        for b in &mut list {
            b.label = versalis::steward::plain(&b.label).map_err(Error::invalid)?;
        }
        if !(1..=8).contains(&list.len())
            || !unique(list.iter().map(|b| b.code.as_str()))
            || !list.iter().all(|b| {
                let gives = [b.gold, b.power, b.tokens];
                (1..=1_000_000).contains(&b.cost)
                    && b.label.chars().count() <= 40
                    && gives.iter().all(|n| (0..=1_000_000).contains(n))
                    && gives.iter().filter(|&&n| n > 0).count() == 1
            })
        {
            return Err(Error::invalid(t!("settings.each_boost_needs_its")));
        }
        write(db, "boosts", &json!(list))?;
        changed.push(t!("settings.boosts").into());
    }
    if changed.is_empty() {
        return Err(Error::invalid(t!("settings.nothing_save")));
    }
    Ok(changed.join(", "))
}
