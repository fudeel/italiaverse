//! What Firebase learns from this server: every account becomes a user of Authentication with a
//! document in `users`, the administrators are in `admin`, and the money that came in or went
//! back is in `payments`. A thread of its own does it, so nobody waits for Google, and a change
//! that did not get through goes out later.
use super::firebase::Firebase;
use super::*;

/// Say that something changed. `note` is the language of an email.
pub(super) fn touch(db: &Connection, kind: &str, id: &str, note: &str) -> Result<()> {
    db.prepare_cached(
        "INSERT INTO outbox(kind,id,note,due) VALUES (?1,?2,?3,?4) ON CONFLICT(kind,id) DO UPDATE SET
        note=excluded.note,due=excluded.due,tries=0,version=outbox.version+1",
    )?
    .execute(params![kind, id, note, now()])?;
    Ok(())
}
/// Send everything once, for a database that Firebase has never seen.
fn everything(db: &Connection) -> Result<()> {
    for (kind, all) in [
        ("user", "SELECT id FROM accounts WHERE password_hash<>''"),
        ("admin", "SELECT account_id FROM admins"),
        (
            "payment",
            "SELECT purchase_id FROM ledger WHERE purchase_id IS NOT NULL AND mode<>'local'",
        ),
    ] {
        let ids: Vec<String> = db
            .prepare(all)?
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        for id in ids {
            touch(db, kind, &id, "")?;
        }
    }
    Ok(())
}
/// Whether the players of this database are in the project of the key. The users of one project
/// mean nothing to another one.
pub(super) fn fits(db: &Connection, fb: &Firebase) -> std::result::Result<(), String> {
    match settings::read::<String>(db, "firebase_project") {
        Ok(Some(known)) if known != fb.project => Err(format!(
            "FIREBASE_KEY is for the project {}, but the players of this database are in {known}.",
            fb.project
        )),
        _ => Ok(()),
    }
}
/// Tie this database to the project of the key, and send everything the first time.
pub(super) fn join(db: &Connection, fb: &Firebase) -> Result<()> {
    if settings::read::<String>(db, "firebase_project")?.is_none() {
        everything(db)?;
        settings::write(db, "firebase_since", &json!(now()))?;
        settings::write(db, "firebase_project", &json!(fb.project))?;
    }
    links(db)
}
/// Until December 2026 an address counted as verified when its owner came from Google. Now it
/// takes the link in the email for everybody, so those players get one, once.
fn links(db: &Connection) -> Result<()> {
    if settings::read::<bool>(db, "google_links")?.is_some() {
        return Ok(());
    }
    let ids: Vec<String> = db
        .prepare("SELECT account_id FROM identities WHERE google IS NOT NULL AND verified=1")?
        .query_map([], |r| r.get(0))?
        .collect::<rusqlite::Result<_>>()?;
    for id in ids {
        // Nobody wrote down which language they read. The game is Italian.
        touch(db, "prove", &id, "it")?;
        db.execute("UPDATE identities SET verified=0 WHERE account_id=?1", [id])?;
    }
    settings::write(db, "google_links", &json!(true))
}
/// Whether a player signed up when there was an email to confirm already. The others were here
/// before, and hear of it only when they want to buy something.
pub(super) fn recent(db: &Connection, u: &auth::User) -> Result<bool> {
    let since: Option<i64> = settings::read(db, "firebase_since")?;
    Ok(since.is_some_and(|s| u.created >= s) && u.email.contains('@'))
}
/// How many changes wait, and for how long the oldest has.
pub(super) fn waiting(db: &Connection) -> Result<(usize, usize)> {
    Ok(db.query_row(
        "SELECT COUNT(*),COALESCE(MAX(tries),0) FROM outbox",
        [],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?)
}

struct Job {
    kind: String,
    id: String,
    note: String,
    tries: u32,
    version: i64,
}
fn next(db: &Connection) -> Result<Option<Job>> {
    Ok(db
        .prepare_cached(
            // The users come first, because the others name them.
            "SELECT kind,id,note,tries,version FROM outbox WHERE due<=?1 ORDER BY kind<>'user',due LIMIT 1",
        )?
        .query_row([now()], |r| {
            Ok(Job {
                kind: r.get(0)?,
                id: r.get(1)?,
                note: r.get(2)?,
                tries: r.get(3)?,
                version: r.get(4)?,
            })
        })
        .optional()?)
}
/// How often an email is worth another try. Afterwards the player asks for a new one.
const MAILS: u32 = 6;
fn send(db: &Connection, cfg: &Config, fb: &Firebase, job: &Job) -> Result<()> {
    let id = job.id.as_str();
    let done = |answer: web::Answer<()>| answer.map_err(members::refused);
    match job.kind.as_str() {
        "user" => user(db, fb, id),
        "admin" => {
            let still = "SELECT 1 FROM admins WHERE account_id=?1";
            if exists(db, still, [id])? {
                let Some(uid) = members::ensure(db, fb, id)? else {
                    return Ok(());
                };
                let email: String =
                    db.query_row("SELECT email FROM accounts WHERE id=?1", [id], |r| r.get(0))?;
                done(fb.save("admin", &uid, &json!({"uid":uid,"email":email})))
            } else if let Some(uid) = members::uid(db, id)? {
                done(fb.forget("admin", &uid))
            } else {
                Ok(())
            }
        }
        "payment" => payment(db, fb, id),
        "prove" => {
            let Some(uid) = members::ensure(db, fb, id)? else {
                return Ok(());
            };
            match fb.update(&uid, json!({"emailVerified":false})) {
                Err(e) if e.reason() == "USER_NOT_FOUND" => {
                    members::mend(db, fb, id)?;
                }
                other => done(other)?,
            }
            touch(db, "user", id, "")?;
            touch(db, "verify", id, &job.note)
        }
        "verify" => {
            let Some(uid) = members::ensure(db, fb, id)? else {
                return Ok(());
            };
            let known = "SELECT 1 FROM identities WHERE account_id=?1 AND verified=1";
            if exists(db, known, [id])? {
                return Ok(());
            }
            done(fb.confirm(&uid, &job.note, members::back(cfg).as_deref()))
        }
        "reset" => {
            if members::ensure(db, fb, id)?.is_none() {
                return Ok(());
            }
            let email: String =
                db.query_row("SELECT email FROM accounts WHERE id=?1", [id], |r| r.get(0))?;
            let back = cfg.public.as_ref().map(|s| format!("{s}/game/login"));
            match fb.forgot(&email, &job.note, back.as_deref()) {
                // Somebody deleted the user in the console of Firebase.
                Err(e) if e.reason() == "EMAIL_NOT_FOUND" => {
                    members::mend(db, fb, id)?;
                    done(fb.forgot(&email, &job.note, back.as_deref()))
                }
                other => done(other),
            }
        }
        _ => Ok(()),
    }
}
/// The user of one account in Authentication and in Firestore, or neither once it is deleted.
fn user(db: &Connection, fb: &Firebase, id: &str) -> Result<()> {
    let done = |answer: web::Answer<()>| answer.map_err(members::refused);
    let live = "SELECT 1 FROM accounts WHERE id=?1 AND password_hash<>''";
    if !exists(db, live, [id])? {
        let Some(uid) = members::uid(db, id)? else {
            return Ok(());
        };
        done(fb.delete(&uid))?;
        done(fb.forget("users", &uid))?;
        done(fb.forget("admin", &uid))?;
        db.execute("DELETE FROM identities WHERE account_id=?1", [id])?;
        return Ok(());
    }
    let Some(mut uid) = members::ensure(db, fb, id)? else {
        return Ok(());
    };
    let (name, email, created, verified): (String, String, i64, bool) = db.query_row(
        "SELECT a.name,a.email,a.created,i.verified FROM accounts a JOIN identities i ON i.account_id=a.id WHERE a.id=?1",
        [id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    match fb.update(&uid, json!({"displayName":name})) {
        Err(e) if e.reason() == "USER_NOT_FOUND" => match members::mend(db, fb, id)? {
            Some(new) => uid = new,
            None => return Ok(()),
        },
        other => done(other)?,
    }
    let fields = json!({
        "name":name,"email":email,"emailVerified":verified,
        "createdAt":{"at":created},"updatedAt":{"at":now()}
    });
    done(fb.save("users", &uid, &fields))
}
/// One payment that came in, with who paid, for what, and what became of it.
fn payment(db: &Connection, fb: &Firebase, id: &str) -> Result<()> {
    let row = db
        .query_row(
            "SELECT p.account_id,p.coins,p.cents,p.mode,p.checkout,p.created,l.created,y.intent,
                COALESCE(o.product,''),COALESCE(o.price,''),COALESCE(o.currency,'eur'),COALESCE(o.status,'paid'),
                a.name,a.email,a.password_hash<>''
            FROM purchases p JOIN ledger l ON l.purchase_id=p.id JOIN accounts a ON a.id=p.account_id
            LEFT JOIN payments y ON y.purchase_id=p.id LEFT JOIN orders o ON o.purchase_id=p.id
            WHERE p.id=?1 AND p.mode<>'local'",
            [id],
            |r| {
                let live: bool = r.get(14)?;
                Ok((
                    r.get::<_, String>(0)?,
                    live,
                    json!({
                        "account":r.get::<_,String>(0)?,"tokens":r.get::<_,i64>(1)?,"amountCents":r.get::<_,i64>(2)?,
                        "live":r.get::<_,String>(3)?=="live","stripeSession":r.get::<_,Option<String>>(4)?,
                        "createdAt":{"at":r.get::<_,i64>(5)?},"paidAt":{"at":r.get::<_,i64>(6)?},
                        "stripePayment":r.get::<_,Option<String>>(7)?,"product":r.get::<_,String>(8)?,
                        "price":r.get::<_,String>(9)?,"currency":r.get::<_,String>(10)?,"status":r.get::<_,String>(11)?,
                        "name":live.then_some(r.get::<_,String>(12)?),"email":live.then_some(r.get::<_,String>(13)?),
                        "updatedAt":{"at":now()}
                    }),
                ))
            },
        )
        .optional()?;
    let Some((account, live, mut fields)) = row else {
        return Ok(());
    };
    // The books keep the payments of a deleted account, without a name or an address.
    if live && let Some(uid) = members::ensure(db, fb, &account)? {
        fields["uid"] = json!(uid);
    }
    fb.save("payments", id, &fields).map_err(members::refused)
}

/// Send what waits. Returns whether Google answers.
fn round(db: &Connection, cfg: &Config, fb: &Firebase) -> Result<bool> {
    while let Some(job) = next(db)? {
        let answer = send(db, cfg, fb, &job);
        let mail = matches!(job.kind.as_str(), "verify" | "reset");
        let Err(e) = answer else {
            db.execute(
                "DELETE FROM outbox WHERE kind=?1 AND id=?2 AND version=?3",
                params![job.kind, job.id, job.version],
            )?;
            continue;
        };
        if mail && job.tries >= MAILS {
            eprintln!("Gave up on an email about an account: {e}");
            db.execute(
                "DELETE FROM outbox WHERE kind=?1 AND id=?2 AND version=?3",
                params![job.kind, job.id, job.version],
            )?;
            continue;
        }
        // Ten seconds at first, and never more than six hours.
        let wait = 10 << job.tries.min(11);
        db.execute(
            "UPDATE outbox SET tries=tries+1,due=?1 WHERE kind=?2 AND id=?3 AND version=?4",
            params![now() + wait, job.kind, job.id, job.version],
        )?;
        if e.0 == 503 {
            return Ok(false);
        }
    }
    Ok(true)
}
/// Keep Firebase up to date for as long as the server runs.
pub(super) fn watch(cfg: Arc<Config>) {
    if cfg.firebase.is_none() {
        return;
    }
    let db = open(&cfg).expect("Cannot open the database for Firebase");
    std::thread::spawn(move || {
        let Some(fb) = &cfg.firebase else { return };
        let site = cfg
            .public
            .as_ref()
            .and_then(|s| s.strip_prefix("https://")?.split(':').next());
        let mut ready = false;
        let mut look = 0;
        loop {
            std::thread::sleep(Duration::from_millis(500));
            if !ready {
                // The first question also fetches what the pages need to know.
                if let Err(e) = fb.about() {
                    eprintln!("Firebase does not answer as it should: {e}");
                    std::thread::sleep(Duration::from_secs(30));
                    continue;
                }
                println!("Firebase connected: {}", fb.project);
                if let Some(Err(e)) = site.map(|s| fb.allow(s)) {
                    eprintln!("The links in emails cannot lead back to this site: {e}");
                }
                ready = true;
            }
            // Soon after the owner tells Google about this site, the button appears.
            if now() >= look {
                if look > 0 {
                    let _ = fb.renew();
                }
                google::look(&cfg);
                look = now() + if google::unknown() { 120 } else { 6 * 3600 };
            }
            if !round(&db, &cfg, fb).unwrap_or(false) {
                std::thread::sleep(Duration::from_secs(10));
            }
        }
    });
}
