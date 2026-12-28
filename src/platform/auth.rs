use super::*;

pub(super) struct User {
    pub id: String,
    pub name: String,
    pub email: String,
    pub created: i64,
    pub recovery: bool,
    pub admin: bool,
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
pub(super) fn current(db: &Connection, session: &str) -> Result<Option<User>> {
    Ok(db
        .query_row(
            "SELECT a.id,a.name,a.email,a.created,a.recovery_hash IS NOT NULL,EXISTS(SELECT 1 FROM admins WHERE account_id=a.id) FROM accounts a
        JOIN sessions s ON a.id=s.account_id WHERE s.token_hash=?1 AND s.expires>?2 AND NOT EXISTS (SELECT 1 FROM suspended_accounts WHERE account_id=a.id)",
            params![session, now()],
            |r| {
                Ok(User {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    email: r.get(2)?,
                    created: r.get(3)?,
                    recovery: r.get(4)?,
                    admin: r.get(5)?,
                })
            },
        )
        .optional()?)
}
fn wrong() -> Error {
    Error(401, t!("auth.email_password_or_recovery").into())
}
pub(super) fn sign_in(
    db: &mut Connection,
    cfg: &Config,
    path: &str,
    v: &Value,
    out: &mut Option<String>,
) -> Result<Value> {
    let registering = path == "/api/register";
    let email = if registering { email(v)? } else { identity(v)? };
    let value = field(v, "password")?;
    let recovering = path == "/api/recover";
    if registering && !settings::signups(db)? {
        return Err(Error(403, t!("auth.new_accounts_closed_now").into()));
    }
    let new_hash = if registering || recovering {
        crypto::password(value)?
    } else {
        String::new()
    };
    let (id, original) = if registering {
        (crypto::random(), String::new())
    } else {
        let record = db
            .query_row(
                "SELECT id,password_hash FROM accounts WHERE email=?1",
                [&email],
                |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
            )
            .optional()?;
        if !recovering {
            let hash = record
                .as_ref()
                .map(|r| r.1.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or("pbkdf2-sha256$600000$dummy$invalid");
            if !crypto::verify(value, hash) {
                return Err(wrong());
            }
        }
        record.ok_or_else(wrong)?
    };
    let tx = transaction(db)?;
    if exists(
        &tx,
        "SELECT 1 FROM suspended_accounts WHERE account_id=?1",
        [&id],
    )? {
        return Err(wrong());
    }
    if registering {
        if tx.execute("INSERT INTO accounts (id,email,name,password_hash,created) VALUES (?1,?2,?3,?4,?5) ON CONFLICT(email) DO NOTHING",
            params![id,email,name(v)?,new_hash,now()])?==0 {
            return Err(Error(409,t!("auth.email_already_registered_sign").into()));
        }
    } else if recovering {
        let code = crypto::digest(field(v, "code")?.trim());
        if !exists(
            &tx,
            "SELECT 1 FROM accounts WHERE id=?1 AND email=?2 AND recovery_hash=?3",
            params![id, email, code],
        )? {
            return Err(wrong());
        }
        reset(&tx, &id, &new_hash)?;
    } else if !exists(
        &tx,
        "SELECT 1 FROM accounts WHERE id=?1 AND email=?2 AND password_hash=?3",
        params![id, email, original],
    )? {
        return Err(wrong());
    }
    let token = crypto::random();
    let age = 30 * 24 * 3600;
    tx.execute("DELETE FROM sessions WHERE expires<=?1", [now()])?;
    tx.execute(
        "INSERT INTO sessions(token_hash,account_id,expires) VALUES (?1,?2,?3)",
        params![crypto::digest(&token), id, now() + age],
    )?;
    let admin = exists(&tx, "SELECT 1 FROM admins WHERE account_id=?1", [&id])?;
    tx.commit()?;
    *out = Some(cookie(cfg, &token, age));
    Ok(json!({"admin":admin}))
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
    for table in ["sessions", "admins", "suspended_accounts", "lessons"] {
        tx.execute(&format!("DELETE FROM {table} WHERE account_id=?1"), [id])?;
    }
    tx.execute(
        "UPDATE accounts SET email=?1,name='Former player',password_hash='',recovery_hash=NULL WHERE id=?2",
        params![format!("deleted-{id}"), id],
    )?;
    Ok(())
}

pub(super) fn change(
    db: &mut Connection,
    w: &World,
    u: &User,
    session: &str,
    path: &str,
    v: &Value,
) -> Result<Value> {
    let original: String = db.query_row(
        "SELECT password_hash FROM accounts WHERE id=?1",
        [&u.id],
        |r| r.get(0),
    )?;
    if !crypto::verify(field(v, "current")?, &original) {
        return Err(Error::invalid(t!("auth.current_password_incorrect")));
    }
    let new_hash = if path == "/api/password" {
        Some(crypto::password(field(v, "password")?)?)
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
    if path == "/api/profile" {
        let email = address(v, &u.email)?;
        if exists(
            &tx,
            "SELECT 1 FROM accounts WHERE email=?1 AND id<>?2",
            params![email, u.id],
        )? {
            return Err(Error(409, t!("auth.address_already_use").into()));
        }
        tx.execute(
            "UPDATE accounts SET email=?1,name=?2 WHERE id=?3",
            params![email, name(v)?, u.id],
        )?;
        audit::rename(&tx, &u.id, &u.name, name(v)?)?;
    } else if path == "/api/delete-account" {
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
