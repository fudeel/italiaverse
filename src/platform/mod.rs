//! Account-backed campaigns. Browser tokens from the simulator are never credentials here.
mod admin;
mod audit;
mod auth;
mod backup;
mod billing;
mod config;
mod crypto;
mod export;
mod firebase;
mod games;
mod google;
mod lessons;
mod members;
mod mirror;
mod rooms;
mod settings;
mod shop;
mod weather;
mod web;

use crate::{header, reader, respond};
pub use config::{Config, hide};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde_json::{Value, json};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, mpsc},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tiny_http::{Method, Request};
use versalis::{
    calendar::italian,
    game::{Command, Game},
    geo::{REGIONS, World},
    language::{self, Language},
    peace::PEACE_DAYS,
    setup::Setup,
    t,
};

#[derive(Debug)]
struct Error(u16, String);
type Result<T> = std::result::Result<T, Error>;
/// For the console of the server, which is in English.
impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(&language::current().read(&self.1))
    }
}
impl Error {
    fn internal() -> Self {
        Self(500, t!("server.could_not_complete_request").into())
    }
    fn invalid(msg: impl Into<String>) -> Self {
        Self(422, msg.into())
    }
    fn denied() -> Self {
        Self(403, t!("server.you_cannot_do_campaign").into())
    }
    fn missing() -> Self {
        Self(
            404,
            t!("server.campaign_unavailable_return_dashboard").into(),
        )
    }
    fn login() -> Self {
        Self(401, t!("server.sign_continue").into())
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
        .ok_or_else(|| Error::invalid(t!("word.missing", k)))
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

/// Every step can run again on a database that already has it. The number of steps is the
/// version of the database.
const MIGRATIONS: [&str; 5] = [
    include_str!("../../migrations/001_platform.sql"),
    include_str!("../../migrations/002_administration.sql"),
    include_str!("../../migrations/003_public_games.sql"),
    include_str!("../../migrations/004_tutorials.sql"),
    include_str!("../../migrations/005_services.sql"),
];
fn migrate(db: &Connection) -> rusqlite::Result<()> {
    for step in MIGRATIONS {
        db.execute_batch(step)?;
    }
    db.pragma_update(None, "user_version", MIGRATIONS.len())
}
/// Accounts and games are for the eyes of the server only.
fn private_folder(path: &std::path::Path) -> std::io::Result<()> {
    if path.as_os_str().is_empty() || path.is_dir() {
        return Ok(());
    }
    let mut dir = std::fs::DirBuilder::new();
    dir.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut dir, 0o700);
    dir.create(path)
}
/// Open the database and bring it up to date. A database from an earlier release is copied to
/// the backups first.
fn prepare(cfg: &Config) -> Result<Connection> {
    let trouble = |e| Error(500, format!("Cannot create the database folder: {e}"));
    private_folder(cfg.db.parent().unwrap_or(&cfg.db)).map_err(trouble)?;
    let mut db = open(cfg)?;
    db.execute_batch("PRAGMA journal_mode=WAL;")?;
    let version: usize = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    let used = "SELECT 1 FROM sqlite_master WHERE name='accounts'";
    if version < MIGRATIONS.len() && exists(&db, used, [])? {
        let copy = backup::now(&db, cfg, "before-update-")?;
        println!("Saved the database before the update as {}", copy.display());
    }
    let tx = db.transaction()?;
    migrate(&tx)?;
    tx.commit()?;
    Ok(db)
}

/// What the owner of the server can do from its command line, next to or without the server.
/// Each returns what to tell them.
pub enum Task {
    /// Make the account with this email an administrator.
    Appoint(String),
    /// Give an account a new password.
    Password(String, String),
    Backup,
    Restore(String),
    /// Try the keys of Firebase and Stripe without starting the server.
    Check,
}
/// What the keys open. The first one that opens nothing is an error.
fn check(db: &Connection, cfg: &Config) -> std::result::Result<String, String> {
    let mut said = vec![];
    let named = !cfg.admin_email.is_empty();
    if named && auth::email(&json!({"email":cfg.admin_email})).is_err() {
        return Err("IV_ADMIN_EMAIL is not an email address.".into());
    }
    if let Some(fb) = &cfg.firebase {
        let about = fb
            .about()
            .map_err(|e| format!("Firebase refuses the key: {e}"))?;
        fb.storage()
            .map_err(|e| format!("Firestore refuses the key: {e}"))?;
        mirror::fits(db, fb)?;
        said.push(format!("Firebase: the project {} answers.", fb.project));
        if !about.email {
            return Err("Firebase: turn on Email/Password under Authentication.".into());
        }
        if about.google.is_none() {
            said.push("Firebase: signing in with Google is off.".into());
        }
        let bare = "SELECT 1 FROM accounts WHERE email=?1 AND password_hash<>''";
        if !named && exists(db, bare, [admin::FIRST]).map_err(|e| e.to_string())? {
            said.push("Firebase: the administrator has no email address yet, so no user.".into());
        }
    } else {
        said.push("Firebase: no key. Accounts stay on this server.".into());
    }
    match cfg.mode {
        "live" | "test" => {
            let shelf = shop::refresh(cfg).map_err(|e| format!("Stripe refuses the key: {e}"))?;
            let real = if cfg.mode == "live" { "real" } else { "test" };
            let names: Vec<_> = shelf.offers.iter().map(|o| o.name.as_str()).collect();
            said.push(format!(
                "Stripe: {real} money, {} products for tokens: {}",
                names.len(),
                names.join(", ")
            ));
            for (name, why) in &shelf.odd {
                let why = language::current().read(why);
                said.push(format!("Stripe: the game cannot sell {name}. {why}"));
            }
        }
        _ if !cfg.secret.is_empty() => {
            return Err(
                "Stripe: this is no key that works here. A live key needs a site with HTTPS."
                    .into(),
            );
        }
        _ => said.push("Stripe: no key. Nobody can buy tokens with money.".into()),
    }
    Ok(said.join("\n"))
}
pub fn perform(cfg: &Config, task: Task) -> std::result::Result<String, String> {
    let work = || -> Result<String> {
        let mut db = prepare(cfg)?;
        Ok(match task {
            Task::Check => check(&db, cfg).map_err(|e| Error(500, e))?,
            Task::Appoint(who) => {
                admin::appoint(&db, &who)?;
                format!("{who} can now open {}/admin", cfg.base)
            }
            Task::Password(who, new) => {
                admin::set_password(&db, cfg, &who, &new)?;
                format!("{who} has a new password and has to sign in again.")
            }
            Task::Backup => {
                let copy = backup::now(&db, cfg, "")?;
                format!("Saved the database as {}", copy.display())
            }
            Task::Restore(file) => {
                let safe = backup::restore(&mut db, cfg, &file)?;
                format!(
                    "Restored {file}. What was there before is in {}",
                    safe.display()
                )
            }
        })
    };
    work().map_err(|e| e.to_string())
}
/// Whether a request comes from somebody who is signed in as an administrator.
pub struct Guard(Connection, Arc<Config>);
impl Guard {
    pub fn new(cfg: Arc<Config>) -> Self {
        Self(open(&cfg).expect("Cannot open the database"), cfg)
    }
    pub fn admits(&self, req: &Request) -> bool {
        auth::current(&self.0, &auth::session(req, &self.1))
            .is_ok_and(|u| u.is_some_and(|u| u.admin))
    }
}

pub struct Portal {
    pub config: Arc<Config>,
    queue: mpsc::SyncSender<Request>,
}
impl Portal {
    pub fn start(config: Config, world: Arc<World>) -> Self {
        let mut db = prepare(&config).unwrap_or_else(|e| panic!("Cannot open the database: {e}"));
        db.execute("DELETE FROM sessions WHERE expires<=?1", [now()])
            .unwrap();
        db.execute(
            "UPDATE campaigns SET tick_ms=?1 WHERE tick_ms=0 AND archived=0 AND finished=0",
            [now_ms()],
        )
        .unwrap();
        admin::found(&db).expect("Cannot create the administrator");
        if let Err(e) = members::introduce(&mut db, &config) {
            eprintln!("IV_ADMIN_EMAIL: {e}");
        }
        if let Some(fb) = &config.firebase {
            if let Err(e) = mirror::fits(&db, fb) {
                eprintln!("{e}");
                std::process::exit(1)
            }
            mirror::join(&db, fb).expect("Cannot prepare the accounts for Firebase");
        }
        println!(
            "SQLite at {} | Payments: {}",
            config.db.display(),
            config.mode
        );
        if admin::untouched(&db).unwrap_or(false) {
            println!(
                "\nWARNING: the administrator still has the first password. Sign in at {}/admin\n\
                as admin with the password admin and change it, or run this file with\n\
                --password admin. Until then anyone who can open the page can run this server.\n",
                config.base
            );
        }
        let config = Arc::new(config);
        backup::watch(config.clone());
        weather::watch(config.clone());
        mirror::watch(config.clone());
        shop::watch(config.clone());
        let (queue, rx) = mpsc::sync_channel::<Request>(64);
        let rx = Arc::new(Mutex::new(rx));
        let limits = Arc::new(Mutex::new(Limits::default()));
        for _ in 0..6 {
            let (cfg, w, rx, limits) = (config.clone(), world.clone(), rx.clone(), limits.clone());
            let mut connection = open(&cfg).expect("Cannot open worker database");
            std::thread::spawn(move || {
                language::speak_coded();
                loop {
                    let next = rx.lock().unwrap().recv();
                    let Ok(mut req) = next else { break };
                    let mut cookie = None;
                    let output = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        api(&mut req, &cfg, &mut connection, &w, &limits, &mut cookie)
                    }))
                    .unwrap_or_else(|_| Err(Error::internal()));
                    let (status, mut json, cookie) = match output {
                        Ok(v) => (200, v, cookie),
                        Err(Error(status, error)) => (status, json!({"error":error}), None),
                    };
                    reader(&req).translate(&mut json);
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
    pub fn submit(&self, req: Request) {
        if let Err(mpsc::TrySendError::Full(req) | mpsc::TrySendError::Disconnected(req)) =
            self.queue.try_send(req)
        {
            let error = reader(&req).read(t!("server.busy")).into_owned();
            let json = json!({"error":error}).to_string();
            crate::reply(req, 503, "application/json", json.as_bytes());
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
            return Err(Error(429, t!("server.too_many_requests_try").into()));
        }
        *n += 1;
        Ok(())
    }
}

/// Whether a request comes from the pages of this server, as far as the browser tells.
pub fn same_origin(req: &Request, cfg: &Config) -> bool {
    let origin = header(req, "Origin");
    let expected = cfg
        .public
        .clone()
        .unwrap_or_else(|| format!("http://{}", header(req, "Host")));
    (origin.is_empty() || origin == expected) && header(req, "Sec-Fetch-Site") != "cross-site"
}
fn api(
    req: &mut Request,
    cfg: &Config,
    db: &mut Connection,
    w: &World,
    limits: &Mutex<Limits>,
    cookie: &mut Option<String>,
) -> Result<Value> {
    let path = req.url().split('?').next().unwrap().to_owned();
    let webhook = path == "/api/stripe/webhook";
    let get = matches!(
        path.as_str(),
        "/api/session"
            | "/api/games"
            | "/api/public"
            | "/api/live"
            | "/api/wallet"
            | "/api/lessons"
            | "/api/my-data"
    );
    let v = if get && req.method() == &Method::Get {
        Value::Null
    } else if !get && req.method() == &Method::Post {
        if (!webhook && !same_origin(req, cfg))
            || header(req, "Content-Type").split(';').next() != Some("application/json")
        {
            return Err(Error(403, t!("server.only_same_origin_json").into()));
        }
        let max = if webhook { 262144 } else { 32768 };
        if req.body_length().is_none_or(|n| n > max) {
            return Err(Error(413, t!("server.request_too_large").into()));
        }
        let mut bytes = Vec::new();
        req.as_reader()
            .read_to_end(&mut bytes)
            .map_err(|_| Error::invalid(t!("server.invalid_request")))?;
        if webhook {
            return billing::webhook(db, cfg, header(req, "Stripe-Signature"), &bytes);
        }
        serde_json::from_slice(&bytes).map_err(|_| Error::invalid(t!("server.invalid_json")))?
    } else {
        return Err(Error(405, t!("server.unsupported_method").into()));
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
            | "/api/forgot"
            | "/api/google"
    ) {
        // Behind the public address every visitor arrives through the proxy, which adds who asked.
        let asked = header(req, "X-Forwarded-For").rsplit(',').next();
        let ip = asked
            .map(str::trim)
            .filter(|ip| cfg.public.is_some() && !ip.is_empty())
            .map(str::to_owned)
            .or_else(|| req.remote_addr().map(|a| a.ip().to_string()))
            .unwrap_or_default();
        limits.lock().unwrap().check(format!("auth:{ip}"), 30)?;
        if let Some(email) = v["email"].as_str() {
            limits
                .lock()
                .unwrap()
                .check(format!("email:{}", email.trim().to_ascii_lowercase()), 10)?;
        }
    }
    let language = reader(req).code.as_str();
    match path.as_str() {
        "/api/register" | "/api/login" | "/api/recover" => {
            return auth::sign_in(db, cfg, &path, &v, language, cookie);
        }
        "/api/forgot" => return auth::forgot(db, cfg, &v, language),
        "/api/google" => {
            return google::sign_in(db, cfg, &v, header(req, "Cookie"), language, cookie);
        }
        "/api/logout" => return auth::logout(db, cfg, &session, cookie),
        _ => (),
    }
    let user = auth::current(db, &session)?;
    let steward = user.as_ref().is_some_and(|u| u.admin);
    if path == "/api/session" {
        let mut v = settings::public(db, cfg)?;
        v["user"] = json!(user.as_ref().map(
            |u| json!({"name":u.name,"email":u.email,"created":u.created,"recovery":u.recovery,
                "verified":u.verified,"password":u.password,"google":u.google,"fresh":u.fresh})
        ));
        if let Some(u) = user
            .as_ref()
            .filter(|u| cfg.firebase.is_some() && !u.verified)
        {
            v["user"]["unconfirmed"] = json!(mirror::recent(db, u)?);
        }
        // Whether addresses get verified, and whether the button of Google leads somewhere.
        v["firebase"] = json!(cfg.firebase.is_some());
        v["google"] = json!(google::ready(cfg));
        v["balance"] = json!(match &user {
            Some(u) => billing::balance(db, cfg, &u.id)?,
            None => 0,
        });
        v["admin"] = json!(steward);
        v["first_password"] = json!(steward && admin::untouched(db)?);
        v["mode"] = json!(cfg.mode);
        v["regions"] = json!(REGIONS);
        v["peace"] = json!(PEACE_DAYS);
        return Ok(v);
    }
    if path == "/api/live" {
        return games::live(db, w, user.as_ref());
    }
    if path == "/api/admin" {
        let u = user.ok_or_else(Error::login)?;
        if !u.admin {
            return Err(Error(403, t!("server.only_administrators_can_open").into()));
        }
        return admin::manage(db, w, cfg, &u, &v, language);
    }
    let u = user.ok_or_else(Error::login)?;
    if matches!(
        path.as_str(),
        "/api/checkout"
            | "/api/verify"
            | "/api/create"
            | "/api/join"
            | "/api/invite"
            | "/api/my-data"
    ) {
        limits
            .lock()
            .unwrap()
            .check(format!("{path}:{}", u.id), 12)?;
    }
    // The page asks again while a payment is on its way.
    if matches!(path.as_str(), "/api/manage" | "/api/confirm") {
        let key = format!("{path}:{}", u.id);
        limits.lock().unwrap().check(key, 40)?;
    }
    match path.as_str() {
        "/api/profile"
        | "/api/password"
        | "/api/recovery-code"
        | "/api/signout-others"
        | "/api/delete-account" => auth::change(db, w, cfg, &u, &session, (&path, &v), language),
        "/api/verify" => members::verify(db, cfg, &u, &v, language),
        "/api/room" => rooms::view(db, w, &u, &v),
        "/api/manage" => rooms::manage(db, w, &u, &v),
        "/api/games" => games::list(db, w, &u),
        "/api/public" => games::public(db, &u),
        "/api/lessons" => lessons::list(db, &u),
        "/api/lesson" => lessons::play(db, w, &u, cfg, &v, reader(req)),
        "/api/create" => games::create(db, w, &u, &v),
        "/api/invite" | "/api/join" => games::join(db, w, &u, &v, path == "/api/join"),
        "/api/archive" => games::archive(db, &u, &v),
        "/api/state" | "/api/order" | "/api/spend" => {
            games::play(db, w, &u, cfg, &path, &v, reader(req))
        }
        "/api/my-data" => export::collect(db, w, &u),
        "/api/wallet" => {
            // The store asks for this, so it shows what Stripe sells at this moment.
            if cfg.stripe() {
                shop::fresh(cfg, 60);
            }
            let mut v = billing::history(db, cfg, &u.id)?;
            v["packs"] = settings::offers(db, cfg)?;
            Ok(v)
        }
        "/api/checkout" => billing::checkout(db, cfg, &u, &v, reader(req)),
        "/api/confirm" => billing::confirm(db, cfg, &u, &v),
        _ => Err(Error(404, t!("server.unknown_endpoint").into())),
    }
}
