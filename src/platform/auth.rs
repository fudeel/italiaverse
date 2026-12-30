//! Signing in and everything a player can change about their account.
use super::*;

pub(super) struct User {
    pub id: String,
    pub name: String,
    pub email: String,
    pub created: i64,
    pub recovery: bool,
    pub admin: bool,
    /// Whether the player opened the link that came to their address.
    pub verified: bool,
    /// Whether there is a password. Without one the player signs in with Google.
    pub password: bool,
    pub google: bool,
    /// Whether they signed in only a moment ago.
    pub fresh: bool,
}
pub(super) fn email(v: &Value) -> Result<String> {
    let value = field(v, "email")?.trim().to_ascii_lowercase();
    let (a, b) = value.split_once('@').unwrap_or_default();
    if value.len() > 254
        || a.is_empty()
        || b.contains('@')
        || !b.contains('.')
        || b.split('.').any(str::is_empty)
        || !value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".-_+@".contains(&c))
    {
        return Err(Error::invalid(t!("auth.enter_valid_email_address")));
    }
    Ok(value)
}
/// What somebody signs in with. The first administrator has a user name instead of an address,
/// and no player can choose one.
pub(super) fn identity(v: &Value) -> Result<String> {
    let value = field(v, "email")?.trim().to_ascii_lowercase();
    if value.contains('@') {
        return email(v);
    }
    if value.is_empty() || value.len() > 40 {
        return Err(Error::invalid(t!("auth.enter_email_address")));
    }
    Ok(value)
}
/// The address after a change of profile. A user name stays until it becomes an address.
pub(super) fn address(v: &Value, now: &str) -> Result<String> {
    if v["email"] == now {
        Ok(now.to_owned())
    } else {
        email(v)
    }
}
pub(super) fn name(v: &Value) -> Result<&str> {
    let s = field(v, "name")?.trim();
    if !versalis::lobby::valid_name(s) {
        return Err(Error::invalid(t!("auth.use_1_20_letters")));
    }
    Ok(s)
}
fn key(cfg: &Config) -> &'static str {
    if cfg.public.is_some() {
        "__Host-iv"
    } else {
        "iv_session"
    }
}
fn cookie(cfg: &Config, token: &str, age: i64) -> String {
    format!(
        "{}={token}; Path=/; Max-Age={age}; HttpOnly; SameSite=Lax{}",
        key(cfg),
        if cfg.public.is_some() { "; Secure" } else { "" }
    )
}
pub(super) fn session(req: &Request, cfg: &Config) -> String {
    let token = header(req, "Cookie")
        .split(';')
        .filter_map(|s| s.trim().split_once('='))
        .find(|(k, _)| *k == key(cfg))
        .map_or("", |(_, v)| v);
    crypto::digest(token)
}
/// How long a session lasts, in seconds.
const AGE: i64 = 30 * 24 * 3600;
pub(super) fn current(db: &Connection, session: &str) -> Result<Option<User>> {
    Ok(db
        .query_row(
            "SELECT a.id,a.name,a.email,a.created,a.recovery_hash IS NOT NULL,EXISTS(SELECT 1 FROM admins WHERE account_id=a.id),
            COALESCE(i.verified,0),a.password_hash<>?3 OR COALESCE(i.password,0),i.google IS NOT NULL,s.expires>?4
        FROM accounts a JOIN sessions s ON a.id=s.account_id LEFT JOIN identities i ON i.account_id=a.id
        WHERE s.token_hash=?1 AND s.expires>?2 AND NOT EXISTS (SELECT 1 FROM suspended_accounts WHERE account_id=a.id)",
            params![session, now(), members::KEPT, now() + AGE - 600],
            |r| {
                Ok(User {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    email: r.get(2)?,
                    created: r.get(3)?,
                    recovery: r.get(4)?,
                    admin: r.get(5)?,
                    verified: r.get(6)?,
                    password: r.get(7)?,
                    google: r.get(8)?,
                    fresh: r.get(9)?,
                })
            },
        )
        .optional()?)
}
pub(super) fn wrong() -> Error {
    Error(401, t!("auth.email_password_or_recovery").into())
}
/// Open a session for an account. A suspended one stays out.
pub(super) fn admit(
    tx: &rusqlite::Transaction,
    cfg: &Config,
    id: &str,
    out: &mut Option<String>,
) -> Result<Value> {
    if !exists(
        tx,
        "SELECT 1 FROM accounts a WHERE id=?1 AND password_hash<>'' AND NOT EXISTS (SELECT 1 FROM suspended_accounts WHERE account_id=a.id)",
        [id],
    )? {
        return Err(wrong());
    }
    let token = crypto::random();
    tx.execute("DELETE FROM sessions WHERE expires<=?1", [now()])?;
    tx.execute(
        "INSERT INTO sessions(token_hash,account_id,expires) VALUES (?1,?2,?3)",
        params![crypto::digest(&token), id, now() + AGE],
    )?;
    *out = Some(cookie(cfg, &token, AGE));
    let admin = exists(tx, "SELECT 1 FROM admins WHERE account_id=?1", [id])?;
    Ok(json!({"admin":admin}))
}
/// Add an account, unless its address is taken.
pub(super) fn insert(db: &Connection, id: &str, email: &str, name: &str, hash: &str) -> Result<()> {
    if db.execute(
        "INSERT INTO accounts(id,email,name,password_hash,created) VALUES (?1,?2,?3,?4,?5) ON CONFLICT(email) DO NOTHING",
        params![id, email, name, hash, now()],
    )? == 0
    {
        return Err(taken());
    }
    Ok(())
}
pub(super) fn taken() -> Error {
    Error(409, t!("auth.email_already_registered_sign").into())
}
/// Create an account with a password, for a player or by an administrator. With Firebase its
/// user is there first, and the email with the link to confirm the address follows.
pub(super) fn register(
    db: &mut Connection,
    cfg: &Config,
    v: &Value,
    language: &str,
) -> Result<String> {
    let (email, name) = (email(v)?, name(v)?);
    let password = field(v, "password")?;
    crypto::acceptable(password)?;
    if exists(db, "SELECT 1 FROM accounts WHERE email=?1", [&email])? {
        return Err(taken());
    }
    let id = crypto::random();
    let person = match &cfg.firebase {
        Some(fb) => {
            let who = (id.as_str(), email.as_str(), name);
            Some(members::found(db, fb, who, false, Some(password))?)
        }
        None => None,
    };
    let hash = match &person {
        Some(_) => members::KEPT.into(),
        None => crypto::hash(password),
    };
    let tx = transaction(db)?;
    let added = insert(&tx, &id, &email, name, &hash);
    if let (Err(e), Some(fb)) = (&added, &cfg.firebase) {
        let _ = fb.delete(&id);
        return Err(Error(e.0, e.1.clone()));
    }
    added?;
    if let Some(p) = &person {
        members::note(&tx, &id, p)?;
        mirror::touch(&tx, "verify", &id, language)?;
    }
    mirror::touch(&tx, "user", &id, "")?;
    tx.commit()?;
    Ok(id)
}
pub(super) fn sign_in(
    db: &mut Connection,
    cfg: &Config,
    path: &str,
    v: &Value,
    language: &str,
    out: &mut Option<String>,
) -> Result<Value> {
    if path == "/api/register" {
        if !settings::signups(db)? {
            return Err(Error(403, t!("auth.new_accounts_closed_now").into()));
        }
        let id = register(db, cfg, v, language)?;
        let tx = transaction(db)?;
        let mut result = admit(&tx, cfg, &id, out)?;
        tx.commit()?;
        // The page says that an email is on its way.
        result["mailed"] = json!(cfg.firebase.is_some());
        return Ok(result);
    }
    let who = identity(v)?;
    let value = field(v, "password")?;
    let id = if path == "/api/recover" {
        crypto::acceptable(value)?;
        let code = crypto::digest(field(v, "code")?.trim());
        let id: String = db
            .query_row(
                "SELECT a.id FROM accounts a WHERE a.recovery_hash=?2 AND a.password_hash<>''
                AND (a.email=?1 OR a.id=(SELECT account_id FROM user_names WHERE name=?1))
                AND NOT EXISTS (SELECT 1 FROM suspended_accounts WHERE account_id=a.id)",
                params![who, code],
                |r| r.get(0),
            )
            .optional()?
            .ok_or_else(wrong)?;
        // The code works once, also for two people at the same time.
        if db.execute(
            "UPDATE accounts SET recovery_hash=NULL WHERE id=?1 AND recovery_hash=?2",
            params![id, code],
        )? == 0
        {
            return Err(wrong());
        }
        let hash = members::password(db, cfg, &id, value).inspect_err(|_| {
            // It is still good when the new password could not be saved.
            let _ = db.execute(
                "UPDATE accounts SET recovery_hash=?1 WHERE id=?2 AND recovery_hash IS NULL",
                params![code, id],
            );
        })?;
        reset(db, &id, &hash)?;
        id
    } else {
        members::enter(db, cfg, &who, value)?
    };
    let tx = transaction(db)?;
    let result = admit(&tx, cfg, &id, out)?;
    tx.commit()?;
    Ok(result)
}
/// Send an email with a link for a new password. The answer never says whether the account
/// exists.
pub(super) fn forgot(db: &Connection, cfg: &Config, v: &Value, language: &str) -> Result<Value> {
    if cfg.firebase.is_none() {
        return Err(Error(404, t!("server.unknown_endpoint").into()));
    }
    let id: Option<String> = db
        .query_row(
            "SELECT id FROM accounts WHERE password_hash<>'' AND
            (email=?1 OR id=(SELECT account_id FROM user_names WHERE name=?1))",
            [identity(v)?],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(id) = id {
        mirror::touch(db, "reset", &id, language)?;
    }
    Ok(json!({}))
}

pub(super) fn logout(
    db: &Connection,
    cfg: &Config,
    session: &str,
    out: &mut Option<String>,
) -> Result<Value> {
    db.execute("DELETE FROM sessions WHERE token_hash=?1", [session])?;
    *out = Some(cookie(cfg, "", 0));
    Ok(json!({}))
}

/// Set a new password from outside, and sign out every device that used the old one.
pub(super) fn reset(db: &Connection, id: &str, hash: &str) -> Result<()> {
    db.execute(
        "UPDATE accounts SET password_hash=?1,recovery_hash=NULL WHERE id=?2",
        params![hash, id],
    )?;
    db.execute("DELETE FROM sessions WHERE account_id=?1", [id])?;
    Ok(())
}
/// Delete an account for good. Its regions go on under the computer and the wallet entries stay
/// for the books, without a name or an address.
pub(super) fn erase(tx: &rusqlite::Transaction, w: &World, id: &str) -> Result<()> {
    let games: Vec<String> = tx
        .prepare("SELECT campaign_id FROM seats WHERE account_id=?1 UNION SELECT id FROM campaigns WHERE owner_id=?1 AND state<>''")?
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for game in games {
        rooms::Room::open(tx, w, &game)?.forget(tx, id)?;
    }
    let name: String = tx.query_row("SELECT name FROM accounts WHERE id=?1", [id], |r| r.get(0))?;
    audit::rename(tx, id, &name, t!("lobby.former_player"))?;
    for table in [
        "sessions",
        "admins",
        "suspended_accounts",
        "lessons",
        "user_names",
    ] {
        tx.execute(&format!("DELETE FROM {table} WHERE account_id=?1"), [id])?;
    }
    // Firebase forgets the player too, and the payments there lose the name and the address.
    let paid: Vec<String> = tx
        .prepare("SELECT purchase_id FROM ledger WHERE account_id=?1 AND purchase_id IS NOT NULL")?
        .query_map([id], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for purchase in paid {
        mirror::touch(tx, "payment", &purchase, "")?;
    }
    tx.execute("DELETE FROM outbox WHERE kind<>'payment' AND id=?1", [id])?;
    mirror::touch(tx, "user", id, "")?;
    tx.execute(
        "UPDATE accounts SET email=?1,name='Former player',password_hash='',recovery_hash=NULL WHERE id=?2",
        params![format!("deleted-{id}"), id],
    )?;
    Ok(())
}

/// Write a new address or name. Whoever had a user name keeps it for signing in. `language` is
/// the one of the email about the new address, when Firebase can send it.
pub(super) fn rewrite(
    tx: &rusqlite::Transaction,
    id: &str,
    old: &str,
    email: &str,
    name: Option<&str>,
    language: Option<&str>,
) -> Result<()> {
    tx.execute(
        "UPDATE accounts SET email=?1,name=COALESCE(?2,name) WHERE id=?3",
        params![email, name, id],
    )?;
    if email != old {
        if !old.contains('@') {
            tx.execute(
                "INSERT INTO user_names(name,account_id) VALUES (?1,?2) ON CONFLICT DO NOTHING",
                params![old, id],
            )?;
        }
        tx.execute("UPDATE identities SET verified=0 WHERE account_id=?1", [id])?;
        mirror::touch(tx, "admin", id, "")?;
        if let Some(language) = language {
            mirror::touch(tx, "verify", id, language)?;
        }
    }
    mirror::touch(tx, "user", id, "")
}
/// Change the name and the address of an account, here and at Firebase.
pub(super) fn profile(
    db: &mut Connection,
    cfg: &Config,
    (id, old, called): (&str, &str, &str),
    v: &Value,
    language: &str,
) -> Result<()> {
    let (email, name) = (address(v, old)?, name(v)?);
    let used = |db: &Connection| {
        exists(
            db,
            "SELECT 1 FROM accounts WHERE email=?1 AND id<>?2",
            params![email, id],
        )
    };
    let taken = || Error(409, t!("auth.address_already_use").into());
    if used(db)? {
        return Err(taken());
    }
    if email != old {
        members::address(db, cfg, id, &email, name)?;
    }
    let tx = transaction(db)?;
    if used(&tx)? {
        return Err(taken());
    }
    let language = cfg.firebase.as_ref().map(|_| language);
    rewrite(&tx, id, old, &email, Some(name), language)?;
    audit::rename(&tx, id, called, name)?;
    tx.commit()?;
    Ok(())
}

pub(super) fn change(
    db: &mut Connection,
    w: &World,
    cfg: &Config,
    u: &User,
    session: &str,
    (path, v): (&str, &Value),
    language: &str,
) -> Result<Value> {
    let saved = |db: &Connection| -> Result<String> {
        let sql = "SELECT password_hash FROM accounts WHERE id=?1";
        Ok(db.query_row(sql, [&u.id], |r| r.get(0))?)
    };
    let original = saved(db)?;
    members::confirm(db, cfg, u, &original, v)?;
    if path == "/api/profile" {
        profile(db, cfg, (&u.id, &u.email, &u.name), v, language)?;
        return Ok(json!({}));
    }
    let new_hash = if path == "/api/password" {
        Some(members::password(db, cfg, &u.id, field(v, "password")?)?)
    } else {
        None
    };
    let tx = transaction(db)?;
    if !exists(
        &tx,
        "SELECT 1 FROM accounts a JOIN sessions s ON a.id=s.account_id WHERE s.token_hash=?1 AND a.password_hash=?2",
        params![session, original],
    )? {
        return Err(Error::login());
    }
    let mut result = json!({});
    if path == "/api/delete-account" {
        if u.admin && !exists(&tx, "SELECT 1 FROM admins WHERE account_id<>?1", [&u.id])? {
            return Err(Error::invalid(t!("auth.you_only_administrator_give")));
        }
        erase(&tx, w, &u.id)?;
        let about = audit::About {
            user: Some(&u.id),
            ..Default::default()
        };
        audit::note(
            &tx,
            t!("lobby.former_player"),
            about,
            "erase",
            t!("auth.deleted_their_own_account"),
        )?;
    } else if path == "/api/recovery-code" {
        let code = crypto::random();
        tx.execute(
            "UPDATE accounts SET recovery_hash=?1 WHERE id=?2",
            params![crypto::digest(&code), u.id],
        )?;
        result = json!({"code":code});
    } else {
        if let Some(hash) = new_hash {
            tx.execute(
                "UPDATE accounts SET password_hash=?1,recovery_hash=NULL WHERE id=?2",
                params![hash, u.id],
            )?;
        }
        tx.execute(
            "DELETE FROM sessions WHERE account_id=?1 AND token_hash<>?2",
            params![u.id, session],
        )?;
    }
    tx.commit()?;
    Ok(result)
}
