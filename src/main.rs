//! Portable host for the player portal and the independent local simulator.
mod platform;
use flate2::{Compression, write::GzEncoder};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    io::{self, Write},
    net::TcpListener,
    path::Path,
    process::Command as Process,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tiny_http::{Header, Method, Request, Response, Server};
use versalis::{
    game::{Command, Game, Scale},
    geo::World,
};
const MAP: &str = include_str!("../data/italy.topo.json");
const COMUNI: &str = include_str!("../data/comuni.topo.json");
const SAVE: &str = "saves/admin.json";
const PLAYERS: &str = "saves/players.json";
const PORT: u16 = 8080;
/// Players who polled this recently show as online.
const ONLINE: Duration = Duration::from_secs(6);

/// Browsers and the regions they command. Tokens stay on the host and are never served.
#[derive(Default)]
struct Lobby {
    tokens: BTreeMap<String, usize>,
    seen: HashMap<String, Instant>,
    online: bool,
}
impl Lobby {
    fn load(g: &Game) -> Self {
        let mut tokens: BTreeMap<String, usize> = fs::read(PLAYERS)
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        tokens.retain(|_, r| g.human(*r));
        Self {
            tokens,
            ..Default::default()
        }
    }
    fn save(&self) {
        let _ = fs::create_dir_all("saves");
        if let Err(e) = fs::write(PLAYERS, serde_json::to_vec(&self.tokens).unwrap()) {
            eprintln!("Could not save players: {e}");
        }
    }
    fn recent(&self, r: usize, within: Duration) -> bool {
        self.tokens
            .iter()
            .any(|(t, &s)| s == r && self.seen.get(t).is_some_and(|at| at.elapsed() < within))
    }
    /// Connection status is only for display. A disconnect never releases a seat.
    fn free(&self, g: &Game, r: usize) -> bool {
        r < 20 && g.active_region(r) && !g.human(r)
    }
    /// Hand a region to a browser, releasing whatever it held before.
    fn assign(&mut self, token: &str, r: usize) {
        self.tokens.retain(|t, s| t != token && *s != r);
        self.tokens.insert(token.to_owned(), r);
        self.seen.insert(token.to_owned(), Instant::now());
    }
    fn lobby(&self, g: &Game, admin: bool) -> Vec<u8> {
        let admin = admin && !g.players.iter().any(|s| s.host);
        let regions: Vec<_> = (0..20)
            .map(|r| {
                serde_json::json!({
                    "provinces": g.provinces.iter().filter(|p| p.owner == r).count(),
                    "player": g.player(r).map(|s| s.name.clone()),
                    "free": self.free(g, r),
                })
            })
            .collect();
        serde_json::to_vec(&serde_json::json!({"lobby": true, "admin": admin, "regions": regions, "result": g.victory.result, "units": g.scale == Scale::Units}))
            .unwrap()
    }
    /// The world from one seat, with who is online now.
    fn view(&self, g: &Game, w: &World, r: usize) -> Vec<u8> {
        let mut v = g.look(w, r);
        for s in &mut v.players {
            s.online = self.recent(s.region, ONLINE);
        }
        serde_json::to_vec(&v).unwrap()
    }
}
/// Browsers name themselves with a random token kept in local storage.
fn token(req: &Request) -> Option<String> {
    let t = header(req, "X-Player");
    ((16..=64).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
        .then(|| t.to_owned())
}
/// Commands that steer the shared clock or edit the world belong to the host machine.
fn admin_only(cmd: &Command) -> bool {
    matches!(
        cmd,
        Command::Configure(_)
            | Command::VictoryFocus(_)
            | Command::FreePlay
            | Command::Speed(_)
            | Command::Advance(_)
            | Command::AwaitShipment(_)
            | Command::Next
            | Command::Reset(_)
            | Command::Edit { .. }
            | Command::Funds { .. }
            | Command::Steward(_)
    )
}
fn save(g: &Game) -> io::Result<()> {
    fs::create_dir_all("saves")?;
    let tmp = "saves/admin.json.tmp";
    fs::write(tmp, serde_json::to_vec(g)?)?;
    fs::rename(tmp, SAVE)
}
/// A different climate for every new campaign.
fn moment() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(1, |t| t.as_nanos() as u64)
}
fn load(w: &World) -> Game {
    if !Path::new(SAVE).exists() {
        let mut g = Game::new(w, 11);
        g.settle_climate(moment());
        return g;
    }
    let mut g: Game = serde_json::from_slice(&fs::read(SAVE).expect("read admin save"))
        .expect("Invalid admin save. Back it up before resetting.");
    if g.version < versalis::game::SAVE_VERSION {
        let backup = format!("saves/admin-v{}.backup.json", g.version);
        if !Path::new(&backup).exists() {
            fs::copy(SAVE, backup).expect("Could not back up original save");
        }
    }
    g.migrate(w).expect("Invalid campaign");
    g.settle_climate(moment());
    g.speed = 0;
    g
}
fn reply(req: Request, status: u16, mime: &str, data: &[u8]) {
    respond(req, status, mime, data, None)
}
/// A file of the web client, ready to send: its fingerprint and a smaller copy for browsers
/// that unpack it.
struct Packed {
    etag: String,
    small: Option<Vec<u8>>,
}
fn pack(path: &str, mime: &str, bytes: &[u8]) -> Arc<Packed> {
    use sha2::Digest;
    static PACKED: Mutex<BTreeMap<String, Arc<Packed>>> = Mutex::new(BTreeMap::new());
    if let Some(p) = PACKED.lock().unwrap().get(path) {
        return p.clone();
    }
    let hash = sha2::Sha256::digest(bytes);
    let etag = hash[..12].iter().map(|b| format!("{b:02x}")).collect();
    let small = (!mime.starts_with("image/")).then(|| {
        let mut out = GzEncoder::new(Vec::new(), Compression::default());
        out.write_all(bytes).unwrap();
        out.finish().unwrap()
    });
    let p = Arc::new(Packed { etag, small });
    PACKED.lock().unwrap().insert(path.to_owned(), p.clone());
    p
}
/// Send a file of the web client from its own thread, so a visitor on a slow line holds up
/// nobody else. Browsers keep it and ask again only whether it has changed.
fn serve(req: Request, mime: &'static str, bytes: &'static [u8]) {
    std::thread::spawn(move || {
        let path = req.url().split('?').next().unwrap().to_owned();
        let file = pack(&path, mime, bytes);
        let tag = format!("\"{}\"", file.etag);
        let known = header(&req, "If-None-Match").contains(&tag);
        let zip = header(&req, "Accept-Encoding").contains("gzip");
        let small = file.small.as_deref().filter(|_| zip);
        let data = if known { &[] } else { small.unwrap_or(bytes) };
        let age = if matches!(mime, "image/png" | "image/webp" | "font/ttf") {
            "public, max-age=3600"
        } else {
            "no-cache"
        };
        let mut res = secure(Response::from_data(data), mime, age)
            .with_status_code(if known { 304 } else { 200 })
            .with_header(Header::from_bytes("ETag", tag).unwrap())
            .with_header(Header::from_bytes("Vary", "Accept-Encoding").unwrap());
        if small.is_some() && !known {
            res.add_header(Header::from_bytes("Content-Encoding", "gzip").unwrap());
        }
        let _ = req.respond(res);
    });
}
/// The headers every answer carries.
fn secure<R: io::Read>(res: Response<R>, mime: &str, cache: &str) -> Response<R> {
    [
        ("Content-Type", mime),
        ("Cache-Control", cache),
        ("X-Content-Type-Options", "nosniff"),
        ("Referrer-Policy", "same-origin"),
        ("Cross-Origin-Resource-Policy", "same-origin"),
        (
            "Content-Security-Policy",
            "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; object-src 'none'; frame-ancestors 'none'",
        ),
    ]
    .into_iter()
    .fold(res, |res, (name, value)| {
        res.with_header(Header::from_bytes(name, value).unwrap())
    })
}
fn respond(req: Request, status: u16, mime: &str, data: &[u8], cookie: Option<String>) {
    let mut res = secure(Response::from_data(data), mime, "no-store").with_status_code(status);
    if let Some(value) = cookie {
        res.add_header(Header::from_bytes("Set-Cookie", value).unwrap());
    }
    let _ = req.respond(res);
}
fn header<'a>(req: &'a Request, name: &'static str) -> &'a str {
    req.headers()
        .iter()
        .find(|h| h.field.equiv(name))
        .map_or("", |h| h.value.as_str())
}
/// Run one player's command from their seat. Returns the new world or the reason it failed.
fn command(
    g: &Game,
    w: &World,
    lobby: &mut Lobby,
    token: &str,
    seat: Option<usize>,
    admin: bool,
    cmd: Command,
) -> Result<(Game, usize), (u16, String)> {
    let refuse = |code: u16, msg: &str| Err((code, msg.to_owned()));
    let mut next = g.clone();
    let Some(r) = seat else {
        let Command::Join { region, ref name } = cmd else {
            return refuse(401, "Choose a region first");
        };
        if !lobby.free(g, region) {
            return refuse(409, "That region is taken. Choose another");
        }
        next.apply(
            w,
            Command::Join {
                region,
                name: name.clone(),
            },
        )
        .map_err(|e| (422, e))?;
        // A second browser on the host machine plays as a guest.
        if admin && !g.players.iter().any(|s| s.host) {
            next.players.last_mut().unwrap().host = true;
        } else {
            next.region = g.region;
        }
        lobby.assign(token, region);
        return Ok((next, region));
    };
    if admin_only(&cmd) && (!admin || !g.player(r).is_some_and(|s| s.host)) {
        return refuse(403, "Only the host controls the clock and admin tools");
    }
    match cmd {
        Command::Join { .. } => refuse(409, "You already command a region"),
        Command::Switch(n) => {
            if n == r {
                return refuse(409, "You already command that region");
            }
            if !lobby.free(g, n) {
                return refuse(409, "Another player commands that region");
            }
            let (name, host) = g
                .player(r)
                .map_or(("Host".into(), admin), |s| (s.name.clone(), s.host));
            next.unseat(r);
            next.region = r;
            next.apply(w, Command::Switch(n)).map_err(|e| (422, e))?;
            next.seat(n, &name, host).map_err(|e| (422, e))?;
            if !host {
                next.region = g.region;
            }
            lobby.assign(token, n);
            Ok((next, n))
        }
        Command::Reset(n) => {
            next.apply(w, Command::Reset(n)).map_err(|e| (422, e))?;
            next.seat(n, g.player(r).map_or("Host", |p| &p.name), true)
                .map_err(|e| (422, e))?;
            lobby.tokens.clear();
            lobby.assign(token, n);
            Ok((next, n))
        }
        cmd => {
            next.region = r;
            next.apply(w, cmd).map_err(|e| (422, e))?;
            next.region = g.region;
            Ok((next, r))
        }
    }
}
fn handle(
    mut req: Request,
    g: &mut Game,
    lobby: &mut Lobby,
    w: &World,
    wasm: &'static [u8],
    port: u16,
    portal: &platform::Portal,
) {
    let host = header(&req, "Host").to_owned();
    let local_host = host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}");
    let admin = local_host
        && req.remote_addr().is_some_and(|a| a.ip().is_loopback())
        && portal.config.public.is_none()
        && [
            "Forwarded",
            "X-Forwarded-For",
            "X-Real-IP",
            "X-Forwarded-Host",
            "X-Forwarded-Proto",
        ]
        .iter()
        .all(|h| header(&req, h).is_empty());
    let path = req.url().split('?').next().unwrap();
    // The simulator belongs to this computer. The administration checks accounts itself.
    if matches!(path, "/admin" | "/admin/" | "/api/game" | "/api/command") && !admin {
        return reply(
            req,
            403,
            "text/plain",
            b"Simulator only available directly on this computer.",
        );
    }
    if let Some(origin) = &portal.config.public {
        if origin != &format!("https://{host}") {
            return reply(req, 403, "text/plain", b"Use the configured public URL.");
        }
    } else if !local_host
        && !(lobby.online
            && host
                .strip_suffix(&format!(":{port}"))
                .is_some_and(|ip| ip.parse::<std::net::Ipv4Addr>().is_ok()))
    {
        return reply(req, 403, "text/plain", b"Local access only");
    }
    if path.starts_with("/api/")
        && !matches!(
            path,
            "/api/map" | "/api/comuni" | "/api/game" | "/api/command"
        )
    {
        return portal.submit(req, admin);
    }
    let token = token(&req);
    let seat = token
        .as_ref()
        .and_then(|t| lobby.tokens.get(t))
        .copied()
        .filter(|&r| g.human(r));
    if let (Some(t), Some(_)) = (&token, seat) {
        lobby.seen.insert(t.clone(), Instant::now());
    }
    if req.method() == &Method::Post && req.url() == "/api/command" {
        let origin = header(&req, "Origin");
        if (!origin.is_empty() && origin != format!("http://{host}"))
            || header(&req, "Content-Type") != "application/json"
            || req.body_length().unwrap_or(16385) > 16384
        {
            return reply(req, 403, "text/plain", b"JSON commands from this page only");
        }
        let Some(t) = token else {
            return reply(req, 401, "text/plain", b"Reload the page to join");
        };
        let Ok(cmd) = serde_json::from_reader::<_, Command>(req.as_reader()) else {
            return reply(req, 400, "text/plain", b"Invalid command");
        };
        let (next, r) = match command(g, w, lobby, &t, seat, admin, cmd) {
            Ok(done) => done,
            Err((code, e)) => return reply(req, code, "text/plain", e.as_bytes()),
        };
        if let Err(e) = save(&next) {
            eprintln!("Save failed: {e}");
            return reply(req, 500, "text/plain", b"Save failed. Command rolled back.");
        }
        lobby.tokens.retain(|_, s| next.human(*s));
        lobby.save();
        *g = next;
        return reply(req, 200, "application/json", &lobby.view(g, w, r));
    }
    if req.method() != &Method::Get {
        return reply(req, 405, "text/plain", b"Unsupported method");
    }
    let (mime, bytes): (&'static str, &'static [u8]) = match req.url().split('?').next().unwrap() {
        "/" => (
            "text/html; charset=utf-8",
            include_bytes!("../web/home.html"),
        ),
        "/game" | "/game/" | "/game/new" | "/game/account" | "/game/credits" | "/game/login"
        | "/game/register" | "/game/recover" | "/game/join" | "/game/manage" | "/dashboard"
        | "/account" | "/credits" => (
            "text/html; charset=utf-8",
            include_bytes!("../web/portal.html"),
        ),
        "/admin/manage" => (
            "text/html; charset=utf-8",
            include_bytes!("../web/manage.html"),
        ),
        "/admin/manage.js" => ("text/javascript", include_bytes!("../web/manage.js")),
        "/admin/manage.css" => ("text/css", include_bytes!("../web/manage.css")),
        "/home.js" => ("text/javascript", include_bytes!("../web/home.js")),
        "/home.css" => ("text/css", include_bytes!("../web/home.css")),
        "/kit.js" => ("text/javascript", include_bytes!("../web/kit.js")),
        "/stage.js" => ("text/javascript", include_bytes!("../web/stage.js")),
        "/regions.js" => ("text/javascript", include_bytes!("../web/regions.js")),
        "/poster.webp" => ("image/webp", include_bytes!("../web/poster.webp")),
        "/poster-tall.webp" => ("image/webp", include_bytes!("../web/poster-tall.webp")),
        "/night.webp" => ("image/webp", include_bytes!("../web/night.webp")),
        "/hud.css" => ("text/css", include_bytes!("../web/hud.css")),
        "/portal.js" => ("text/javascript", include_bytes!("../web/portal.js")),
        "/portal.css" => ("text/css", include_bytes!("../web/portal.css")),
        "/atlas.js" => ("text/javascript", include_bytes!("../web/atlas.js")),
        "/cin.ttf" => ("font/ttf", include_bytes!("../web/cin.ttf")),
        "/game/play" | "/admin" | "/admin/" => (
            "text/html; charset=utf-8",
            include_bytes!("../web/index.html"),
        ),
        "/bridge.js" => ("text/javascript", include_bytes!("../web/bridge.js")),
        "/scene.js" => ("text/javascript", include_bytes!("../web/scene.js")),
        "/terrain.js" => ("text/javascript", include_bytes!("../web/terrain.js")),
        "/camera.js" => ("text/javascript", include_bytes!("../web/camera.js")),
        "/ribbons.js" => ("text/javascript", include_bytes!("../web/ribbons.js")),
        "/scatter.js" => ("text/javascript", include_bytes!("../web/scatter.js")),
        "/hold.js" => ("text/javascript", include_bytes!("../web/hold.js")),
        "/life.js" => ("text/javascript", include_bytes!("../web/life.js")),
        "/models.js" => ("text/javascript", include_bytes!("../web/models.js")),
        "/flight.js" => ("text/javascript", include_bytes!("../web/flight.js")),
        "/landscape.png" => ("image/png", include_bytes!("../web/landscape.png")),
        "/style.css" => ("text/css", include_bytes!("../web/style.css")),
        "/game.wasm" => ("application/wasm", wasm),
        "/catalog.json" => {
            return reply(
                req,
                200,
                "application/json",
                versalis::catalog::snapshot().as_bytes(),
            );
        }
        "/api/map" => ("application/json", MAP.as_bytes()),
        "/api/comuni" => ("application/json", COMUNI.as_bytes()),
        "/api/game" => {
            return match seat {
                Some(r) => reply(req, 200, "application/json", &lobby.view(g, w, r)),
                None => reply(req, 401, "application/json", &lobby.lobby(g, admin)),
            };
        }
        "/meadow.png" => ("image/png", include_bytes!("../web/meadow.png")),
        "/relief.png" => ("image/png", include_bytes!("../web/relief.png")),
        "/dm.ttf" => ("font/ttf", include_bytes!("../web/dm.ttf")),
        _ => return reply(req, 404, "text/plain", b"Not found"),
    };
    serve(req, mime, bytes)
}
#[cfg(not(feature = "portable"))]
fn client() -> Vec<u8> {
    std::env::set_current_dir(env!("CARGO_MANIFEST_DIR")).unwrap();
    if !std::env::args().any(|a| a == "--skip-build") {
        let ok = Process::new("cargo")
            .args([
                "build",
                "--lib",
                "--locked",
                "--release",
                "--target",
                "wasm32-unknown-unknown",
                "--target-dir",
                "target",
            ])
            .status()
            .expect("Run with cargo installed");
        assert!(
            ok.success(),
            "WebAssembly build failed. Check rustup target add wasm32-unknown-unknown"
        );
    }
    fs::read("target/wasm32-unknown-unknown/release/versalis.wasm")
        .expect("Missing WebAssembly client")
}
#[cfg(feature = "portable")]
fn client() -> Vec<u8> {
    let exe = std::env::current_exe().unwrap();
    std::env::set_current_dir(exe.parent().unwrap()).unwrap();
    include_bytes!("../target/wasm32-unknown-unknown/release/versalis.wasm").to_vec()
}
fn open_browser(base: &str) {
    let launch =
        cfg!(all(feature = "portable", windows)) || std::env::args().any(|a| a == "--open");
    if !launch || std::env::args().any(|a| a == "--no-open") {
        return;
    }
    if let Err(e) = Process::new(if cfg!(windows) {
        "explorer.exe"
    } else {
        "xdg-open"
    })
    .env_remove("STRIPE_SECRET_KEY")
    .env_remove("STRIPE_WEBHOOK_SECRET")
    .arg(format!("{base}/"))
    .spawn()
    {
        eprintln!("Could not open the browser ({e}). Open {base}/ manually.");
    }
}

// Keep the lock for the lifetime of a default local host. The OS releases it
// even on a forced exit. Windows disallows reading a locked file, so publish
// the selected port separately, only once the database and simulator are ready.
const READY_PORT: &str = "saves/local-host.port";
fn local_instance() -> io::Result<Option<fs::File>> {
    fs::create_dir_all("saves")?;
    let lock = fs::File::options()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open("saves/local-host.lock")?;
    for _ in 0..100 {
        match lock.try_lock() {
            Ok(()) => {
                fs::write(READY_PORT, "")?;
                return Ok(Some(lock));
            }
            Err(fs::TryLockError::WouldBlock) => {
                std::thread::sleep(Duration::from_millis(50));
                if let Ok(value) = fs::read_to_string(READY_PORT)
                    && let Ok(port) = value.trim().parse::<u16>()
                    && port != 0
                {
                    let base = format!("http://127.0.0.1:{port}");
                    println!("Garibaldi is already running at {base}/");
                    open_browser(&base);
                    return Ok(None);
                }
            }
            Err(fs::TryLockError::Error(e)) => return Err(e),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::TimedOut,
        "Another Garibaldi instance is still starting.",
    ))
}

fn listen(bind: &str, port: u16, auto: bool) -> io::Result<TcpListener> {
    // Keep the successful socket bound all the way into the HTTP server.
    // Explicit ports, public URLs and LAN hosts must keep their configured address.
    if !auto {
        return TcpListener::bind((bind, port));
    }
    for candidate in PORT..=PORT + 10 {
        match TcpListener::bind((bind, candidate)) {
            Ok(listener) => return Ok(listener),
            Err(e)
                if matches!(
                    e.kind(),
                    io::ErrorKind::AddrInUse | io::ErrorKind::PermissionDenied
                ) =>
            {
                continue;
            }
            Err(e) => return Err(e),
        }
    }
    TcpListener::bind((bind, 0))
}

fn main() {
    let requested = std::env::args()
        .skip_while(|a| a != "--port")
        .nth(1)
        .map(|p| p.parse::<u16>().expect("Invalid port"));
    let port = requested.unwrap_or(PORT);
    let online = std::env::args().any(|a| a == "--online");
    let wasm: &'static [u8] = client().leak();
    versalis::catalog::load_files();
    let mut config = platform::Config::load(port, online);
    if let Some(email) = std::env::args().skip_while(|a| a != "--admin").nth(1) {
        match platform::appoint(&config, &email) {
            Ok(()) => println!("{email} can now open {}/admin/manage", config.base),
            Err(e) => {
                eprintln!("{e}");
                std::process::exit(1)
            }
        }
        return;
    }
    let auto = requested.is_none() && !online && config.public.is_none();
    let _instance = if auto {
        let Some(lock) = local_instance().expect("Cannot access the local game folder") else {
            return;
        };
        Some(lock)
    } else {
        None
    };
    let bind = if online { "0.0.0.0" } else { "127.0.0.1" };
    let listener = listen(bind, port, auto).unwrap_or_else(|e| {
        eprintln!("Cannot listen on {bind}:{port} ({e}). Try another --port.");
        std::process::exit(1)
    });
    let port = listener
        .local_addr()
        .expect("Could not read the server address")
        .port();
    if config.public.is_none() {
        config.base = format!("http://127.0.0.1:{port}");
    }
    if auto && port != PORT {
        println!("Port {PORT} is unavailable. Using port {port}.");
    }
    let server = Server::from_listener(listener, None).expect("Could not start HTTP server");
    let w = Arc::new(World::new(MAP));
    let portal = platform::Portal::start(config, w.clone());
    let mut g = if portal.config.public.is_none() {
        load(&w)
    } else {
        Game::new(&w, 11)
    };
    let mut lobby = if portal.config.public.is_none() {
        Lobby::load(&g)
    } else {
        Lobby::default()
    };
    lobby.online = online;
    println!("Garibaldi • player portal at {}/", portal.config.base);
    if portal.config.public.is_none() {
        println!("Local simulator: http://127.0.0.1:{port}/admin");
        println!("Administration: http://127.0.0.1:{port}/admin/manage");
    }
    if online && portal.config.public.is_none() {
        // The address other computers use. Connecting a UDP socket sends no packet.
        let lan = std::net::UdpSocket::bind("0.0.0.0:0")
            .and_then(|s| s.connect("192.0.2.1:9").and(s.local_addr()))
            .map(|a| a.ip().to_string())
            .unwrap_or_else(|_| "this-computer".into());
        println!("Online • other players join at http://{lan}:{port} and pick a free region");
    }
    if auto {
        fs::write(READY_PORT, port.to_string()).expect("Cannot publish the game address");
    }
    open_browser(&portal.config.base);
    let mut last = Instant::now();
    let mut saved = last;
    let mut fraction = 0.;
    loop {
        let req = server.recv_timeout(Duration::from_millis(100)).unwrap();
        let now = Instant::now();
        fraction += (now - last).as_secs_f64() * 10. * g.speed as f64;
        last = now;
        if fraction >= 1. {
            let dt = fraction.floor() as i64;
            fraction -= dt as f64;
            g.tick(&w, dt);
            if saved.elapsed().as_secs() >= 2 || g.speed == 0 {
                if let Err(e) = save(&g) {
                    eprintln!("Save failed, pausing clock: {e}");
                    g.speed = 0
                }
                saved = now;
            }
        }
        if let Some(req) = req {
            handle(req, &mut g, &mut lobby, &w, wasm, port, &portal)
        }
    }
}
