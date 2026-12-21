//! Local, single-match administrative host. Never bind this to a public interface.
use std::{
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
const PORT: u16 = 8080;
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
fn handle(mut req: Request, g: &mut Game, w: &World, wasm: &[u8], port: u16) {
    let host = header(&req, "Host");
    if host != format!("127.0.0.1:{port}") && host != format!("localhost:{port}") {
        return reply(req, 403, "text/plain", b"Local access only");
    }
    if req.method() == &Method::Post && req.url() == "/api/command" {
        let origin = header(&req, "Origin");
        if (!origin.is_empty() && origin != format!("http://{host}"))
            || header(&req, "Content-Type") != "application/json"
            || req.body_length().unwrap_or(4097) > 4096
        {
            return reply(req, 403, "text/plain", b"Local JSON commands only");
        }
        let Ok(cmd) = serde_json::from_reader::<_, Command>(req.as_reader()) else {
            return reply(req, 400, "text/plain", b"Invalid command");
        };
        let mut next = g.clone();
        if let Err(e) = next.apply(w, cmd) {
            return reply(req, 422, "text/plain", e.as_bytes());
        }
        if let Err(e) = save(&next) {
            eprintln!("Save failed: {e}");
            return reply(req, 500, "text/plain", b"Save failed. Command rolled back.");
        }
        *g = next;
        return reply(
            req,
            200,
            "application/json",
            &serde_json::to_vec(g).unwrap(),
        );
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
            return reply(
                req,
                200,
                "application/json",
                &serde_json::to_vec(g).unwrap(),
            );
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
    let wasm = client();
    let w = World::new(MAP);
    let mut g = load(&w);
    let server =
        Server::http(("127.0.0.1", port)).expect("Port busy. Stop the previous copy first.");
    println!("ItaliaVersalis • local admin game at http://127.0.0.1:{port}");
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
            handle(req, &mut g, &w, &wasm, port)
        }
    }
}
