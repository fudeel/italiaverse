//! Account-backed campaigns. Browser tokens from the simulator are never credentials here.
mod admin;
mod audit;
mod auth;
mod billing;
mod config;
mod crypto;
mod games;
mod rooms;
mod settings;

use crate::{header, respond};
pub use config::Config;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tiny_http::{Method, Request};
use versalis::{
    game::{Command, Game},
    geo::{REGIONS, World},
};

#[derive(Debug)]
struct Error(u16, String);
type Result<T> = std::result::Result<T, Error>;
impl Error {
    fn internal() -> Self {
        Self(
            500,
            "Could not complete the request. Please try again.".into(),
        )
    }
    fn invalid(msg: impl Into<String>) -> Self {
        Self(422, msg.into())
    }
    fn denied() -> Self {
        Self(403, "You cannot do that in this campaign.".into())
    }
    fn missing() -> Self {
        Self(
            404,
            "Campaign unavailable. Return to your dashboard.".into(),
        )
    }
    fn login() -> Self {
        Self(401, "Sign in to continue.".into())
    }
}
impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        eprintln!("Database operation failed: {e}");
        Self::internal()
    }
}
fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}
fn now() -> i64 {
    now_ms() / 1000
}
fn field<'a>(v: &'a Value, k: &str) -> Result<&'a str> {
    v[k].as_str()
        .ok_or_else(|| Error::invalid(format!("Missing {k}.")))
}
fn open(cfg: &Config) -> rusqlite::Result<Connection> {
    let db = Connection::open(&cfg.db)?;
    db.busy_timeout(Duration::from_secs(5))?;
    db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL;")?;
    Ok(db)
}
fn transaction(db: &mut Connection) -> Result<rusqlite::Transaction<'_>> {
    Ok(db.transaction_with_behavior(TransactionBehavior::Immediate)?)
}
fn exists(db: &Connection, sql: &str, params: impl rusqlite::Params) -> rusqlite::Result<bool> {
    db.prepare_cached(sql)?.exists(params)
}

fn migrate(db: &Connection) -> rusqlite::Result<()> {
    db.execute_batch(include_str!("../../migrations/001_platform.sql"))?;
    db.execute_batch(include_str!("../../migrations/002_administration.sql"))
}
/// Make the account with this email an administrator. This runs on the host itself, next to
/// or without the server.
pub fn appoint(config: &Config, email: &str) -> std::result::Result<(), String> {
    if let Some(dir) = config.db.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let db = open(config).map_err(|e| e.to_string())?;
    migrate(&db).map_err(|e| e.to_string())?;
    admin::appoint(&db, email).map_err(|e| e.1)
}

/// A request, and whether it comes straight from the computer that runs the host.
type Work = (Request, bool);
pub struct Portal {
    pub config: Arc<Config>,
    queue: mpsc::SyncSender<Work>,
}
impl Portal {
    pub fn start(config: Config, world: Arc<World>) -> Self {
        if let Some(dir) = config.db.parent() {
            std::fs::create_dir_all(dir).expect("Cannot create database folder");
        }
        let mut db = open(&config).expect("Cannot open SQLite database");
        db.execute_batch("PRAGMA journal_mode=WAL;")
            .expect("Could not enable WAL");
        let tx = db.transaction().unwrap();
        migrate(&tx).expect("Schema migration failed");
        tx.execute("DELETE FROM sessions WHERE expires<=?1", [now()])
            .unwrap();
        tx.execute(
            "UPDATE campaigns SET tick_ms=?1 WHERE tick_ms=0 AND archived=0 AND finished=0",
            [now_ms()],
        )
        .unwrap();
        tx.commit().unwrap();
        println!(
            "SQLite at {} | Payments: {}",
            config.db.display(),
            config.mode
        );
        if config.stripe() {
            billing::probe(&config);
        }
        let config = Arc::new(config);
        let (queue, rx) = mpsc::sync_channel::<Work>(64);
        let rx = Arc::new(Mutex::new(rx));
        let limits = Arc::new(Mutex::new(Limits::default()));
        for _ in 0..6 {
            let (cfg, w, rx, limits) = (config.clone(), world.clone(), rx.clone(), limits.clone());
            let mut connection = open(&cfg).expect("Cannot open worker database");
            std::thread::spawn(move || {
                loop {
                    let next = rx.lock().unwrap().recv();
                    let Ok((mut req, local)) = next else { break };
                    let mut cookie = None;
                    let output = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        api(
                            &mut req,
                            &cfg,
                            &mut connection,
                            &w,
                            &limits,
                            &mut cookie,
                            local,
                        )
                    }))
                    .unwrap_or_else(|_| Err(Error::internal()));
                    let (status, json, cookie) = match output {
                        Ok(v) => (200, v, cookie),
                        Err(Error(status, error)) => (status, json!({"error":error}), None),
                    };
                    respond(
                        req,
                        status,
                        "application/json",
                        &serde_json::to_vec(&json).unwrap(),
                        cookie,
                    );
                }
            });
        }
        Self { config, queue }
    }
    pub fn submit(&self, req: Request, local: bool) {
        if let Err(
            mpsc::TrySendError::Full((req, _)) | mpsc::TrySendError::Disconnected((req, _)),
        ) = self.queue.try_send((req, local))
        {
            crate::reply(
                req,
                503,
                "application/json",
                br#"{"error":"Server busy. Try again shortly."}"#,
            );
        }
    }
}

#[derive(Default)]
struct Limits(HashMap<String, (Instant, u32)>);
impl Limits {
    fn check(&mut self, key: String, max: u32) -> Result<()> {
        self.0
            .retain(|_, (since, _)| since.elapsed().as_secs() < 60);
        let (_, n) = self.0.entry(key).or_insert((Instant::now(), 0));
        if *n >= max {
            return Err(Error(
                429,
                "Too many requests. Try again in a minute.".into(),
            ));
        }
        *n += 1;
        Ok(())
    }
}

fn api(
    req: &mut Request,
    cfg: &Config,
    db: &mut Connection,
    w: &World,
    limits: &Mutex<Limits>,
    cookie: &mut Option<String>,
    local: bool,
) -> Result<Value> {
    let path = req.url().split('?').next().unwrap().to_owned();
    let webhook = path == "/api/stripe/webhook";
    let get = matches!(path.as_str(), "/api/session" | "/api/games" | "/api/wallet");
    let v = if get && req.method() == &Method::Get {
        Value::Null
    } else if !get && req.method() == &Method::Post {
        let origin = header(req, "Origin");
        let expected = cfg
            .public
            .clone()
            .unwrap_or_else(|| format!("http://{}", header(req, "Host")));
        if (!webhook
            && (!origin.is_empty() && origin != expected
                || header(req, "Sec-Fetch-Site") == "cross-site"))
            || header(req, "Content-Type").split(';').next() != Some("application/json")
        {
            return Err(Error(
                403,
                "Only same-origin JSON requests are accepted.".into(),
            ));
        }
        let max = if webhook { 262144 } else { 32768 };
        if req.body_length().is_none_or(|n| n > max) {
            return Err(Error(413, "Request too large.".into()));
        }
        let mut bytes = Vec::new();
        req.as_reader()
            .read_to_end(&mut bytes)
            .map_err(|_| Error::invalid("Invalid request."))?;
        if webhook {
            return billing::webhook(db, cfg, header(req, "Stripe-Signature"), &bytes);
        }
        serde_json::from_slice(&bytes).map_err(|_| Error::invalid("Invalid JSON."))?
    } else {
        return Err(Error(405, "Unsupported method.".into()));
    };
    let session = auth::session(req, cfg);
    if matches!(
        path.as_str(),
        "/api/register"
            | "/api/login"
            | "/api/recover"
            | "/api/password"
            | "/api/profile"
            | "/api/recovery-code"
            | "/api/signout-others"
            | "/api/delete-account"
    ) {
        let ip = req
            .remote_addr()
            .map(|a| a.ip().to_string())
            .unwrap_or_default();
        limits.lock().unwrap().check(format!("auth:{ip}"), 30)?;
        if let Some(email) = v["email"].as_str() {
            limits
                .lock()
                .unwrap()
                .check(format!("email:{}", email.trim().to_ascii_lowercase()), 10)?;
        }
    }
    match path.as_str() {
        "/api/register" | "/api/login" | "/api/recover" => {
            return auth::sign_in(db, cfg, &path, &v, cookie);
        }
        "/api/logout" => return auth::logout(db, cfg, &session, cookie),
        _ => (),
    }
    let user = auth::current(db, &session)?;
    let steward = local || user.as_ref().is_some_and(|u| u.admin);
    if path == "/api/session" {
        let mut v = settings::public(db, cfg)?;
        v["user"] = json!(user.as_ref().map(
            |u| json!({"name":u.name,"email":u.email,"created":u.created,"recovery":u.recovery})
        ));
        v["balance"] = json!(match &user {
            Some(u) => billing::balance(db, cfg, &u.id)?,
            None => 0,
        });
        v["admin"] = json!(steward);
        v["mode"] = json!(cfg.mode);
        v["regions"] = json!(REGIONS);
        return Ok(v);
    }
    if path == "/api/admin" {
        if !steward {
            return Err(user.map_or_else(Error::login, |_| {
                Error(403, "Only administrators can open this page.".into())
            }));
        }
        let actor = user.filter(|u| u.admin).map_or(
            audit::Actor {
                name: "This computer".into(),
                id: None,
            },
            |u| audit::Actor {
                name: u.name,
                id: Some(u.id),
            },
        );
        return admin::manage(db, w, cfg, &actor, &v);
    }
    let u = user.ok_or_else(Error::login)?;
    if matches!(
        path.as_str(),
        "/api/checkout" | "/api/confirm" | "/api/create" | "/api/join" | "/api/invite"
    ) {
        limits
            .lock()
            .unwrap()
            .check(format!("{path}:{}", u.id), 12)?;
    }
    if path == "/api/manage" {
        let key = format!("{path}:{}", u.id);
        limits.lock().unwrap().check(key, 40)?;
    }
    match path.as_str() {
        "/api/profile"
        | "/api/password"
        | "/api/recovery-code"
        | "/api/signout-others"
        | "/api/delete-account" => auth::change(db, w, &u, &session, &path, &v),
        "/api/room" => rooms::view(db, w, &u, &v),
        "/api/manage" => rooms::manage(db, w, &u, &v),
        "/api/games" => games::list(db, w, &u),
        "/api/create" => games::create(db, w, &u, &v),
        "/api/invite" | "/api/join" => games::join(db, w, &u, &v, path == "/api/join"),
        "/api/archive" => games::archive(db, &u, &v),
        "/api/state" | "/api/order" | "/api/spend" => games::play(db, w, &u, cfg, &path, &v),
        "/api/wallet" => billing::history(db, cfg, &u.id),
        "/api/checkout" => billing::checkout(db, cfg, &u, &v),
        "/api/confirm" => billing::confirm(db, cfg, &u, &v),
        _ => Err(Error(404, "Unknown endpoint.".into())),
    }
}
