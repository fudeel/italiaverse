//! The accounts of this server and their users in Firebase Authentication. The game goes on
//! with its own accounts and sessions. Firebase keeps the passwords, sends the emails and says
//! whether an address is verified. Without its key everything stays on this server.
use super::firebase::{Firebase, Person};
use super::web::Refusal;
use super::*;
use auth::User;

/// In the place of a password hash: Firebase has the password, or there is none.
pub(super) const KEPT: &str = "firebase";

/// What a player reads when Firebase refuses something.
pub(super) fn refused(e: Refusal) -> Error {
    match e.reason() {
        "EMAIL_EXISTS" => Error(409, t!("auth.address_already_use").into()),
        "INVALID_EMAIL" => Error::invalid(t!("auth.enter_valid_email_address")),
        "WEAK_PASSWORD" | "PASSWORD_DOES_NOT_MEET_REQUIREMENTS" => {
            Error::invalid(t!("crypto.use_at_least_12"))
        }
        reason if reason.starts_with("TOO_MANY_ATTEMPTS") => {
            Error(429, t!("auth.wait_before_next").into())
        }
        _ => {
            eprintln!("Firebase refused a request: {e}");
            Error(503, t!("auth.accounts_do_not_answer").into())
        }
    }
}
/// The user of Firebase behind an account.
pub(super) fn uid(db: &Connection, id: &str) -> Result<Option<String>> {
    Ok(db
        .prepare_cached("SELECT uid FROM identities WHERE account_id=?1")?
        .query_row([id], |r| r.get(0))
        .optional()?)
}
/// Whether somebody who still plays has this user of Firebase.
fn owned(db: &Connection, uid: &str) -> Result<bool> {
    Ok(exists(
        db,
        "SELECT 1 FROM identities i JOIN accounts a ON a.id=i.account_id WHERE i.uid=?1 AND a.password_hash<>''",
        [uid],
    )?)
}
/// Whether an address belongs to somebody at Firebase who lost their account here, such as after
/// an old copy of the database came back. Only a verified address counts.
fn stranger(db: &Connection, p: &Person) -> Result<bool> {
    Ok(p.verified && !exists(db, "SELECT 1 FROM identities WHERE uid=?1", [&p.uid])?)
}
/// Remember the user of an account as Firebase describes it.
pub(super) fn note(db: &Connection, id: &str, p: &Person) -> Result<()> {
    db.execute(
        "INSERT INTO identities(account_id,uid,verified,password,changed_ms) VALUES (?1,?2,?3,?4,?5)
        ON CONFLICT(account_id) DO UPDATE SET uid=excluded.uid,verified=excluded.verified,
        password=excluded.password,changed_ms=excluded.changed_ms",
        params![id, p.uid, p.verified, p.password, p.changed],
    )?;
    Ok(())
}
/// Create the user of an account, or find the one that is there already.
pub(super) fn found(
    db: &Connection,
    fb: &Firebase,
    (id, email, name): (&str, &str, &str),
    verified: bool,
    password: Option<&str>,
) -> Result<Person> {
    let mut last = Refusal::default();
    for _ in 0..3 {
        let e = match fb.create(id, email, name, verified, password) {
            Ok(()) => {
                return Ok(Person {
                    uid: id.into(),
                    email: email.into(),
                    name: name.into(),
                    verified,
                    password: password.is_some(),
                    changed: password.map_or(0, |_| soon()),
                });
            }
            Err(e) => e,
        };
        let there = match e.reason() {
            "EMAIL_EXISTS" => fb.named(email).map_err(refused)?,
            "DUPLICATE_LOCAL_ID" => fb.user(id).map_err(refused)?,
            _ => return Err(refused(e)),
        };
        last = e;
        // Without one it left in the meantime.
        let Some(mut p) = there else { continue };
        if p.uid == id {
            // This server made it and could not write that down.
            p.verified = verified || p.verified && p.email == email;
            let mut fields = json!({"email":email,"displayName":name,"emailVerified":p.verified});
            if let Some(password) = password {
                fields["password"] = json!(password);
                (p.password, p.changed) = (true, soon());
            }
            fb.update(id, fields).map_err(refused)?;
            return Ok(p);
        }
        if owned(db, &p.uid)? {
            break;
        }
        if stranger(db, &p)? {
            // The address is proven. Whoever signs up with it has to prove it too.
            if password.is_some() && !verified {
                break;
            }
            return Ok(p);
        }
        fb.delete(&p.uid).map_err(refused)?;
    }
    Err(refused(last))
}
/// Changes that this server makes itself are not a new password from outside. The clocks of two
/// servers differ a little.
fn soon() -> i64 {
    now_ms() + 60_000
}
/// The user of an account that still plays, made now if there is none. None for an account that
/// has only a user name.
pub(super) fn ensure(db: &Connection, fb: &Firebase, id: &str) -> Result<Option<String>> {
    if let Some(uid) = uid(db, id)? {
        return Ok(Some(uid));
    }
    let account = db
        .query_row(
            "SELECT email,name FROM accounts WHERE id=?1 AND password_hash<>'' AND email LIKE '%@%'",
            [id],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        )
        .optional()?;
    let Some((email, name)) = account else {
        return Ok(None);
    };
    let p = found(db, fb, (id, &email, &name), false, None)?;
    note(db, id, &p)?;
    Ok(Some(p.uid))
}
/// Make a user again after somebody deleted it in the console of Firebase. The player sets a new
/// password with an email.
pub(super) fn mend(db: &Connection, fb: &Firebase, id: &str) -> Result<Option<String>> {
    db.execute("DELETE FROM identities WHERE account_id=?1", [id])?;
    ensure(db, fb, id)
}
/// Bring what this server knows about a user up to date, and return it. Whoever had a session
/// from before a new password signs in again.
fn refresh(db: &Connection, fb: &Firebase, id: &str, uid: &str) -> Result<Option<Person>> {
    let Some(p) = fb.user(uid).map_err(refused)? else {
        return Ok(None);
    };
    let (verified, changed): (bool, i64) = db.query_row(
        "SELECT verified,changed_ms FROM identities WHERE account_id=?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if p.password && p.changed > changed {
        db.execute("DELETE FROM sessions WHERE account_id=?1", [id])?;
    }
    // Firebase may still hold an address for verified that only Google vouched for.
    let doubt = "SELECT 1 FROM outbox WHERE kind='prove' AND id=?1";
    let latest = Person {
        changed: p.changed.max(changed),
        verified: p.verified && !exists(db, doubt, [id])?,
        ..p
    };
    note(db, id, &latest)?;
    if latest.verified != verified {
        mirror::touch(db, "user", id, "")?;
    }
    Ok(Some(latest))
}

/// The account that a name or an address and a password open.
pub(super) fn enter(db: &Connection, cfg: &Config, who: &str, password: &str) -> Result<String> {
    let record = db
        .query_row(
            "SELECT id,email,password_hash FROM accounts WHERE password_hash<>'' AND
            (email=?1 OR id=(SELECT account_id FROM user_names WHERE name=?1))",
            [who],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            },
        )
        .optional()?;
    let Some((id, email, hash)) = record else {
        if let Some(fb) = cfg.firebase.as_ref().filter(|_| who.contains('@')) {
            return adopt(db, fb, who, password);
        }
        // As slow as for an account that exists.
        crypto::verify(password, "pbkdf2-sha256$600000$dummy$invalid");
        return Err(auth::wrong());
    };
    let known = hash != KEPT && crypto::verify(password, &hash);
    let linked = match &cfg.firebase {
        Some(fb) => uid(db, &id)?.map(|uid| (fb, uid)),
        None => None,
    };
    let Some((fb, uid)) = linked else {
        return if known { Ok(id) } else { Err(auth::wrong()) };
    };
    if known {
        match fb.user(&uid) {
            // A password from an email replaced the one that this server knows.
            Ok(Some(p)) if p.password => (),
            Ok(Some(_)) => {
                // The player notices nothing: Firebase keeps the same password from now on.
                if crypto::acceptable(password).is_ok() && keep(db, fb, &id, &uid, password).is_ok()
                {
                    db.execute(
                        "UPDATE accounts SET password_hash=?1 WHERE id=?2 AND password_hash=?3",
                        params![KEPT, id, hash],
                    )?;
                }
                return Ok(id);
            }
            _ => return Ok(id),
        }
    }
    check(fb, &email, password, &uid)?;
    // What Firebase says beside the password can wait for the next time.
    let _ = refresh(db, fb, &id, &uid);
    db.execute(
        "UPDATE accounts SET password_hash=?1 WHERE id=?2 AND password_hash<>''",
        params![KEPT, id],
    )?;
    Ok(id)
}
/// Let Firebase check a password.
fn check(fb: &Firebase, email: &str, password: &str, uid: &str) -> Result<()> {
    match fb.enter(email, password) {
        Ok(found) if found == uid => Ok(()),
        Ok(_) => Err(auth::wrong()),
        Err(e) => match e.reason() {
            "INVALID_LOGIN_CREDENTIALS"
            | "INVALID_PASSWORD"
            | "EMAIL_NOT_FOUND"
            | "USER_DISABLED"
            | "MISSING_PASSWORD"
            | "INVALID_EMAIL" => Err(auth::wrong()),
            _ => Err(refused(e)),
        },
    }
}
/// Somebody whom Firebase knows and this server does not. They are back after an old copy of
/// the database replaced a newer one, and begin again with an account of the same user.
fn adopt(db: &Connection, fb: &Firebase, email: &str, password: &str) -> Result<String> {
    let there = fb.named(email).map_err(refused)?;
    let Some(p) = there else {
        return Err(auth::wrong());
    };
    check(fb, email, password, &p.uid)?;
    let id = p.uid.clone();
    if !stranger(db, &p)? || exists(db, "SELECT 1 FROM accounts WHERE id=?1", [&id])? {
        return Err(auth::wrong());
    }
    let name = if versalis::lobby::valid_name(&p.name) {
        &p.name
    } else {
        t!("auth.player")
    };
    auth::insert(db, &id, email, name, KEPT)?;
    note(db, &id, &p)?;
    mirror::touch(db, "user", &id, "")?;
    Ok(id)
}
fn keep(db: &Connection, fb: &Firebase, id: &str, uid: &str, password: &str) -> Result<()> {
    fb.update(uid, json!({"password":password}))
        .map_err(refused)?;
    db.execute(
        "UPDATE identities SET password=1,changed_ms=?1 WHERE account_id=?2",
        params![soon(), id],
    )?;
    Ok(())
}
/// Put a new password where the passwords of this account are. Returns what the account says in
/// the place of a hash.
pub(super) fn password(db: &Connection, cfg: &Config, id: &str, new: &str) -> Result<String> {
    crypto::acceptable(new)?;
    if let Some(fb) = &cfg.firebase
        && let Some(uid) = uid(db, id)?
    {
        keep(db, fb, id, &uid, new)?;
        return Ok(KEPT.into());
    }
    Ok(crypto::hash(new))
}
/// Make sure that the person at the computer is the player, before something that matters.
pub(super) fn confirm(
    db: &Connection,
    cfg: &Config,
    u: &User,
    hash: &str,
    v: &Value,
) -> Result<()> {
    if !u.password {
        // Whoever only uses Google has just come from there.
        return if u.fresh {
            Ok(())
        } else {
            Err(Error(403, t!("auth.sign_in_google_again").into()))
        };
    }
    let wrong = || Error::invalid(t!("auth.current_password_incorrect"));
    let value = field(v, "current")?;
    if hash != KEPT {
        return if crypto::verify(value, hash) {
            Ok(())
        } else {
            Err(wrong())
        };
    }
    let fb = cfg.firebase.as_ref();
    let (Some(fb), Some(uid)) = (fb, uid(db, &u.id)?) else {
        return Err(wrong());
    };
    match check(fb, &u.email, value, &uid) {
        Err(Error(401, _)) => Err(wrong()),
        other => other,
    }
}
/// Move a user of Firebase to a new address, which nobody has verified yet.
pub(super) fn address(
    db: &Connection,
    cfg: &Config,
    id: &str,
    email: &str,
    name: &str,
) -> Result<()> {
    let Some(fb) = &cfg.firebase else {
        return Ok(());
    };
    let Some(uid) = uid(db, id)? else {
        return Ok(());
    };
    let fields = json!({"email":email,"displayName":name,"emailVerified":false});
    match fb.update(&uid, fields.clone()) {
        Err(e) if e.reason() == "EMAIL_EXISTS" => {
            let there = fb.named(email).map_err(refused)?;
            if let Some(p) = there {
                if owned(db, &p.uid)? || stranger(db, &p)? {
                    return Err(refused(e));
                }
                fb.delete(&p.uid).map_err(refused)?;
            }
            fb.update(&uid, fields).map_err(refused)
        }
        other => other.map_err(refused),
    }
}
/// The page that the links in the emails lead back to.
pub(super) fn back(cfg: &Config) -> Option<String> {
    let site = cfg.public.as_ref()?;
    Some(format!("{site}/game/account?verified=1"))
}
/// Look whether a player has opened the link in the email, and send another one on request.
pub(super) fn verify(
    db: &Connection,
    cfg: &Config,
    u: &User,
    v: &Value,
    language: &str,
) -> Result<Value> {
    let Some(fb) = &cfg.firebase else {
        return Err(Error(404, t!("server.unknown_endpoint").into()));
    };
    let nowhere = || Error::invalid(t!("auth.save_address_first"));
    let mut uid = ensure(db, fb, &u.id)?.ok_or_else(nowhere)?;
    let verified = match refresh(db, fb, &u.id, &uid)? {
        Some(p) => p.verified,
        None => {
            uid = mend(db, fb, &u.id)?.ok_or_else(nowhere)?;
            false
        }
    };
    let send = v["send"] == true && !verified;
    if send {
        fb.confirm(&uid, language, back(cfg).as_deref())
            .map_err(refused)?;
        // This one takes the place of an email that still waits.
        db.execute("DELETE FROM outbox WHERE kind='verify' AND id=?1", [&u.id])?;
    }
    Ok(json!({"verified":verified,"sent":send,"email":u.email}))
}
/// Give the first administrator, who has only a user name, the address of the settings.
pub(super) fn introduce(db: &mut Connection, cfg: &Config) -> Result<()> {
    if cfg.admin_email.is_empty() {
        return Ok(());
    }
    let email = auth::email(&json!({"email":cfg.admin_email}))?;
    let tx = transaction(db)?;
    let id: Option<String> = tx
        .query_row(
            "SELECT id FROM accounts WHERE email=?1 AND password_hash<>''",
            [admin::FIRST],
            |r| r.get(0),
        )
        .optional()?;
    let Some(id) = id else { return Ok(()) };
    if exists(&tx, "SELECT 1 FROM accounts WHERE email=?1", [&email])? {
        println!(
            "\nWARNING: another account has the address of IV_ADMIN_EMAIL already, so the\n\
            administrator stays without one. Change or delete that account first.\n"
        );
        return Ok(());
    }
    // The first administrator of an Italian game reads Italian.
    let language = cfg.firebase.as_ref().map(|_| "it");
    auth::rewrite(&tx, &id, admin::FIRST, &email, None, language)?;
    tx.commit()?;
    Ok(())
}
