//! What an administrator can change without a restart: the store, the sign-ups and the notice
//! that every player sees. Each setting is one JSON value, and one that is missing or was
//! never saved falls back to `data/prices.json` and the defaults here.
use super::*;
use versalis::catalog::{Boost, PRICES, Pack};

fn read<T: serde::de::DeserializeOwned>(db: &Connection, name: &str) -> Result<Option<T>> {
    let text: Option<String> = db
        .prepare_cached("SELECT value FROM settings WHERE name=?1")?
        .query_row([name], |r| r.get(0))
        .optional()?;
    Ok(text.and_then(|s| serde_json::from_str(&s).ok()))
}
fn write(db: &Connection, name: &str, value: &Value) -> Result<()> {
    db.execute(
        "INSERT INTO settings(name,value) VALUES (?1,?2) ON CONFLICT(name) DO UPDATE SET value=excluded.value",
        params![name, value.to_string()],
    )?;
    Ok(())
}
pub(super) fn packs(db: &Connection) -> Result<Vec<Pack>> {
    Ok(read(db, "packs")?.unwrap_or_else(|| PRICES.packs.clone()))
}
pub(super) fn boosts(db: &Connection) -> Result<Vec<Boost>> {
    Ok(read(db, "boosts")?.unwrap_or_else(|| PRICES.boosts.clone()))
}
/// Whether players can buy tokens. Real money stays off until an administrator opens the store.
pub(super) fn store(db: &Connection, cfg: &Config) -> Result<bool> {
    Ok(cfg.mode != "disabled" && read(db, "store")?.unwrap_or(cfg.mode != "live"))
}
pub(super) fn signups(db: &Connection) -> Result<bool> {
    Ok(read(db, "signups")?.unwrap_or(true))
}
fn text(db: &Connection, name: &str) -> Result<String> {
    Ok(read(db, name)?.unwrap_or_default())
}
/// The part every visitor may read.
pub(super) fn public(db: &Connection, cfg: &Config) -> Result<Value> {
    Ok(json!({
        "packs":packs(db)?,"boosts":boosts(db)?,"store":store(db,cfg)?,"signups":signups(db)?,
        "notice":text(db,"notice")?,"terms":text(db,"terms")?,"privacy":text(db,"privacy")?,
        "support":text(db,"support")?
    }))
}

fn flag(v: &Value, k: &str) -> Result<bool> {
    v[k].as_bool()
        .ok_or_else(|| Error::invalid(format!("Missing {k}.")))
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
        for (name, what) in [
            ("terms", "the link to your terms"),
            ("privacy", "the link to your privacy policy"),
            ("support", "a support address"),
        ] {
            if text(db, name)?.is_empty() {
                return Err(Error::invalid(format!(
                    "Save {what} before you sell tokens for real money."
                )));
            }
        }
    }
    for name in ["store", "signups"] {
        if !v[name].is_null() {
            let on = flag(v, name)?;
            write(db, name, &json!(on))?;
            changed.push(format!("{name} {}", if on { "open" } else { "closed" }));
        }
    }
    if !v["notice"].is_null() {
        let s = field(v, "notice")?.trim();
        if s.chars().count() > 160 || s.chars().any(char::is_control) {
            return Err(Error::invalid(
                "Keep the announcement under 160 characters.",
            ));
        }
        write(db, "notice", &json!(s))?;
        changed.push("announcement".into());
    }
    for name in ["terms", "privacy"] {
        if !v[name].is_null() {
            let s = field(v, name)?.trim();
            if !s.is_empty()
                && (!s.starts_with("https://") || s.len() > 300 || s.contains(char::is_whitespace))
            {
                return Err(Error::invalid("Use a full https:// address."));
            }
            write(db, name, &json!(s))?;
            changed.push(format!("{name} link"));
        }
    }
    if !v["support"].is_null() {
        let empty = field(v, "support")?.trim().is_empty();
        let s = if empty {
            String::new()
        } else {
            auth::email(&json!({"email":v["support"]}))?
        };
        write(db, "support", &json!(s))?;
        changed.push("support address".into());
    }
    if !v["packs"].is_null() {
        let mut list: Vec<Pack> = serde_json::from_value(v["packs"].clone())
            .map_err(|_| Error::invalid("Fill in every token pack."))?;
        if !(1..=6).contains(&list.len())
            || !unique(list.iter().map(|p| p.code.as_str()))
            // Stripe refuses euro payments below 50 cents.
            || !list.iter().all(|p| {
                (1..=1_000_000).contains(&p.coins) && (50..=1_000_000).contains(&p.cents)
            })
        {
            return Err(Error::invalid(
                "Use 1 to 6 packs with their own codes, at least 1 token and €0.50 each.",
            ));
        }
        list.sort_by_key(|p| p.coins);
        write(db, "packs", &json!(list))?;
        changed.push("token packs".into());
    }
    if !v["boosts"].is_null() {
        let mut list: Vec<Boost> = serde_json::from_value(v["boosts"].clone())
            .map_err(|_| Error::invalid("Fill in every boost."))?;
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
            return Err(Error::invalid(
                "Each boost needs its own code, a price and exactly one reward.",
            ));
        }
        write(db, "boosts", &json!(list))?;
        changed.push("boosts".into());
    }
    if changed.is_empty() {
        return Err(Error::invalid("Nothing to save."));
    }
    Ok(changed.join(", "))
}
