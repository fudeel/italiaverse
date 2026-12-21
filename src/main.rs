//! Game host. By default it serves one local player at 127.0.0.1. With `--online` it also
//! accepts players from the network: each browser claims a free region and sees the world
//! from that seat. Only the player at the host machine controls the clock and admin tools.
use std::{
    collections::{BTreeMap, HashMap},
    fs, io,
    path::Path,
    process::Command as Process,
    time::{Duration, Instant},
};
use tiny_http::{Header, Method, Request, Response, Server};
use versalis::{
    game::{Command, Game},
    geo::World,
};
const MAP: &str = include_str!("../data/italy.topo.json");
const SAVE: &str = "saves/admin.json";
const PLAYERS: &str = "saves/players.json";
const PORT: u16 = 8080;
/// A seat whose browser has not polled for this long may be claimed by someone else.
const AWAY: Duration = Duration::from_secs(20);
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
    /// A region may be claimed when nobody plays it or its player has gone away.
    fn free(&self, g: &Game, r: usize) -> bool {
        r < 20 && g.active_region(r) && (!g.human(r) || !self.recent(r, AWAY))
    }
    /// Hand a region to a browser, releasing whatever it held before.
    fn assign(&mut self, token: &str, r: usize) {
        self.tokens.retain(|t, s| t != token && *s != r);
        self.tokens.insert(token.to_owned(), r);
        self.seen.insert(token.to_owned(), Instant::now());
    }
    fn lobby(&self, g: &Game, admin: bool) -> Vec<u8> {
        let regions: Vec<_> = (0..20)
            .map(|r| {
                serde_json::json!({
                    "provinces": g.provinces.iter().filter(|p| p.owner == r).count(),
                    "player": g.player(r).map(|s| s.name.clone()),
                    "free": self.free(g, r),
                })
            })
            .collect();
        serde_json::to_vec(&serde_json::json!({"lobby": true, "admin": admin, "regions": regions, "result": g.victory.result}))
            .unwrap()
    }
    /// The world from one seat, with who is online now.
    fn view(&self, g: &Game, r: usize) -> Vec<u8> {
        let mut v = g.view(r);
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
    )
}
fn save(g: &Game) -> io::Result<()> {
    fs::create_dir_all("saves")?;
    let tmp = "saves/admin.json.tmp";
    fs::write(tmp, serde_json::to_vec(g)?)?;
    fs::rename(tmp, SAVE)
}
fn load(w: &World) -> Game {
    if !Path::new(SAVE).exists() {
        return Game::new(w, 11);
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
    g.speed = 0;
    g
}
fn reply(req: Request, status: u16, mime: &str, data: &[u8]) {
    let res=Response::from_data(data).with_status_code(status)
 .with_header(Header::from_bytes("Content-Type",mime).unwrap())
 .with_header(Header::from_bytes("Cache-Control",if mime=="image/png"||mime=="font/ttf"{"private, max-age=3600"}else{"no-store"}).unwrap())
 .with_header(Header::from_bytes("X-Content-Type-Options","nosniff").unwrap())
 .with_header(Header::from_bytes("Cross-Origin-Resource-Policy","same-origin").unwrap())
 .with_header(Header::from_bytes("Content-Security-Policy","default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; object-src 'none'; frame-ancestors 'none'").unwrap());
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
        next.unseat(region);
        next.apply(
            w,
            Command::Join {
                region,
                name: name.clone(),
            },
        )
        .map_err(|e| (422, e))?;
        // A second browser on the host machine plays as a guest.
        if admin && !g.players.iter().any(|s| s.host && s.region != region) {
            next.players.last_mut().unwrap().host = true;
        } else {
            next.region = g.region;
        }
        lobby.assign(token, region);
        return Ok((next, region));
    };
    if admin_only(&cmd) && !admin
        || matches!(cmd, Command::FreePlay | Command::VictoryFocus(_))
            && !g.player(r).is_some_and(|s| s.host)
    {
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
            next.unseat(n);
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
            next.seat(n, "Host", true).map_err(|e| (422, e))?;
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
fn handle(mut req: Request, g: &mut Game, lobby: &mut Lobby, w: &World, wasm: &[u8], port: u16) {
    let host = header(&req, "Host").to_owned();
    if !lobby.online && host != format!("127.0.0.1:{port}") && host != format!("localhost:{port}") {
        return reply(req, 403, "text/plain", b"Local access only");
    }
    let admin = req.remote_addr().is_some_and(|a| a.ip().is_loopback());
    let token = token(&req);
    let mut seat = token
        .as_ref()
        .and_then(|t| lobby.tokens.get(t))
        .copied()
        .filter(|&r| g.human(r));
    // The player at the host machine takes the saved region without a lobby.
    if seat.is_none()
        && admin
        && let Some(t) = &token
        && lobby.free(g, g.region)
        && !g.human(g.region)
    {
        let r = g.region;
        if g.seat(r, "Host", true).is_ok() {
            lobby.assign(t, r);
            lobby.save();
            let _ = save(g);
            seat = Some(r);
        }
    }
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
        return reply(req, 200, "application/json", &lobby.view(g, r));
    }
    if req.method() != &Method::Get {
        return reply(req, 405, "text/plain", b"Unsupported method");
    }
    let (mime, bytes): (&str, &[u8]) = match req.url().split('?').next().unwrap() {
        "/" => (
            "text/html; charset=utf-8",
            include_bytes!("../web/index.html"),
        ),
        "/bridge.js" => ("text/javascript", include_bytes!("../web/bridge.js")),
        "/scene.js" => ("text/javascript", include_bytes!("../web/scene.js")),
        "/terrain.js" => ("text/javascript", include_bytes!("../web/terrain.js")),
        "/landscape.png" => ("image/png", include_bytes!("../web/landscape.png")),
        "/style.css" => ("text/css", include_bytes!("../web/style.css")),
        "/game.wasm" => ("application/wasm", wasm),
        "/api/map" => ("application/json", MAP.as_bytes()),
        "/api/game" => {
            return match seat {
                Some(r) => reply(req, 200, "application/json", &lobby.view(g, r)),
                None => reply(req, 401, "application/json", &lobby.lobby(g, admin)),
            };
        }
        "/meadow.png" => ("image/png", include_bytes!("../web/meadow.png")),
        "/relief.png" => ("image/png", include_bytes!("../web/relief.png")),
        "/dm.ttf" => ("font/ttf", include_bytes!("../web/dm.ttf")),
        _ => return reply(req, 404, "text/plain", b"Not found"),
    };
    reply(req, 200, mime, bytes)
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
fn main() {
    let port = std::env::args()
        .skip_while(|a| a != "--port")
        .nth(1)
        .map(|p| p.parse::<u16>().expect("Invalid port"))
        .unwrap_or(PORT);
    let online = std::env::args().any(|a| a == "--online");
    let wasm = client();
    let w = World::new(MAP);
    let mut g = load(&w);
    let mut lobby = Lobby::load(&g);
    lobby.online = online;
    let bind = if online { "0.0.0.0" } else { "127.0.0.1" };
    let server = Server::http((bind, port)).expect("Port busy. Stop the previous copy first.");
    println!("ItaliaVersalis • your game at http://127.0.0.1:{port}");
    if online {
        // The address other computers use. Connecting a UDP socket sends no packet.
        let lan = std::net::UdpSocket::bind("0.0.0.0:0")
            .and_then(|s| s.connect("192.0.2.1:9").and(s.local_addr()))
            .map(|a| a.ip().to_string())
            .unwrap_or_else(|_| "this-computer".into());
        println!("Online • other players join at http://{lan}:{port} and pick a free region");
    }
    #[cfg(target_os = "windows")]
    if (cfg!(feature = "portable") || std::env::args().any(|a| a == "--open"))
        && !std::env::args().any(|a| a == "--no-open")
    {
        let _ = Process::new("explorer.exe")
            .arg(format!("http://127.0.0.1:{port}/"))
            .spawn();
    }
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
            handle(req, &mut g, &mut lobby, &w, &wasm, port)
        }
    }
}
