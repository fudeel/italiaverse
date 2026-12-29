//! Portable host for the website, the players' games, the administration and its simulation.
mod platform;
mod simulator;
use flate2::{Compression, write::GzEncoder};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, IsTerminal, Write},
    net::TcpListener,
    process::Command as Process,
    sync::{Arc, Mutex},
    time::Duration,
};
use tiny_http::{Header, Method, Request, Response, Server};
use versalis::{
    game::Command,
    geo::World,
    language::{self, Language},
    t,
};
const MAP: &str = include_str!("../data/italy.topo.json");
const COMUNI: &str = include_str!("../data/comuni.topo.json");
const PORT: u16 = 8080;

/// Commands that steer the clock or edit the world. Only the simulation takes them as they are.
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
fn reply(req: Request, status: u16, mime: &str, data: &[u8]) {
    respond(req, status, mime, data, None)
}
/// The language of whoever asks: the one they picked on a page, or the one of their browser.
fn reader(req: &Request) -> &'static Language {
    language::preferred(header(req, "Cookie"), header(req, "Accept-Language"))
}
/// An answer in words.
fn say(req: Request, status: u16, text: &str) {
    let text = reader(&req).read(text).into_owned();
    reply(req, status, "text/plain; charset=utf-8", text.as_bytes())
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
    let path = req.url().split('?').next().unwrap().to_owned();
    send(req, path, mime, bytes, None)
}
/// A page in the language of whoever asks. `sections` of the language file hold the texts that
/// its scripts show. Without any the page gets all of them.
fn page(req: Request, name: &'static str, html: &'static str, sections: &[&str]) {
    static PAGES: Mutex<BTreeMap<String, &'static str>> = Mutex::new(BTreeMap::new());
    let language = reader(&req);
    let name = format!("{name}.{}", language.code);
    let html = *PAGES
        .lock()
        .unwrap()
        .entry(name.clone())
        .or_insert_with(|| language.page(html, sections).leak());
    let mime = "text/html; charset=utf-8";
    send(req, name, mime, html.as_bytes(), Some(language))
}
fn send(
    req: Request,
    path: String,
    mime: &'static str,
    bytes: &'static [u8],
    language: Option<&'static Language>,
) {
    std::thread::spawn(move || {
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
        let vary = match language {
            Some(_) => "Accept-Encoding, Accept-Language, Cookie",
            None => "Accept-Encoding",
        };
        let mut res = secure(Response::from_data(data), mime, age)
            .with_status_code(if known { 304 } else { 200 })
            .with_header(Header::from_bytes("ETag", tag).unwrap())
            // The size before packing, for the bar of the loading screen.
            .with_header(Header::from_bytes("X-Size", bytes.len().to_string()).unwrap())
            .with_header(Header::from_bytes("Vary", vary).unwrap());
        if let Some(language) = language {
            let code = language.code.as_bytes();
            res.add_header(Header::from_bytes("Content-Language", code).unwrap());
        }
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
            "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; object-src 'none'; frame-ancestors 'none'; form-action 'self'; base-uri 'none'",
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
fn handle(
    req: Request,
    wasm: &'static [u8],
    port: u16,
    online: bool,
    portal: &platform::Portal,
    simulator: &simulator::Simulator,
) {
    let host = header(&req, "Host");
    let here = match &portal.config.public {
        Some(origin) => origin
            .strip_prefix("https://")
            .is_some_and(|name| name == host),
        // Players reach an open server under any name it has. Without it, only this computer
        // can connect, and a page elsewhere cannot pretend to be it.
        None => {
            online || host == format!("127.0.0.1:{port}") || host == format!("localhost:{port}")
        }
    };
    if !here {
        let text = if portal.config.public.is_some() {
            t!("server.use_public_address")
        } else {
            t!("server.local_access_only")
        };
        return say(req, 403, text);
    }
    let path = req.url().split('?').next().unwrap();
    if matches!(path, "/api/game" | "/api/command") {
        return simulator.submit(req);
    }
    if path.starts_with("/api/") && !matches!(path, "/api/map" | "/api/comuni") {
        return portal.submit(req);
    }
    if req.method() != &Method::Get {
        return say(req, 405, t!("server.unsupported_method"));
    }
    // The administration had this address before. A browser keeps the part after the #.
    if path == "/admin/manage" {
        let to = Header::from_bytes("Location", "/admin").unwrap();
        let _ = req.respond(Response::empty(308).with_header(to));
        return;
    }
    let (mime, bytes): (&'static str, &'static [u8]) = match path {
        "/" => {
            let words = ["language", "forms", "word", "count", "pages", "home"];
            return page(req, "home", include_str!("../web/home.html"), &words);
        }
        "/game" | "/game/" | "/game/new" | "/game/account" | "/game/credits" | "/game/login"
        | "/game/register" | "/game/recover" | "/game/google" | "/game/join" | "/game/manage"
        | "/dashboard" | "/account" | "/credits" => {
            let words = ["language", "forms", "word", "count", "pages", "portal"];
            return page(req, "portal", include_str!("../web/portal.html"), &words);
        }
        "/privacy" => {
            let words = ["language", "forms", "word", "count", "pages"];
            return page(req, "privacy", include_str!("../web/privacy.html"), &words);
        }
        "/admin" | "/admin/" => {
            let words = ["language", "forms", "word", "count", "pages", "manage"];
            return page(req, "manage", include_str!("../web/manage.html"), &words);
        }
        "/admin/manage.js" => ("text/javascript", include_bytes!("../web/manage.js")),
        "/admin/edit.js" => ("text/javascript", include_bytes!("../web/edit.js")),
        "/admin/manage.css" => ("text/css", include_bytes!("../web/manage.css")),
        "/home.js" => ("text/javascript", include_bytes!("../web/home.js")),
        "/home.css" => ("text/css", include_bytes!("../web/home.css")),
        "/privacy.js" => ("text/javascript", include_bytes!("../web/privacy.js")),
        "/consent.js" => ("text/javascript", include_bytes!("../web/consent.js")),
        "/kit.js" => ("text/javascript", include_bytes!("../web/kit.js")),
        "/text.js" => ("text/javascript", include_bytes!("../web/text.js")),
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
        "/game/play" | "/admin/game-simulation" => {
            return page(req, "play", include_str!("../web/index.html"), &[]);
        }
        "/bridge.js" => ("text/javascript", include_bytes!("../web/bridge.js")),
        "/scene.js" => ("text/javascript", include_bytes!("../web/scene.js")),
        "/ground.js" => ("text/javascript", include_bytes!("../web/ground.js")),
        "/brush.js" => ("text/javascript", include_bytes!("../web/brush.js")),
        "/terrain.js" => ("text/javascript", include_bytes!("../web/terrain.js")),
        "/camera.js" => ("text/javascript", include_bytes!("../web/camera.js")),
        "/ribbons.js" => ("text/javascript", include_bytes!("../web/ribbons.js")),
        "/scatter.js" => ("text/javascript", include_bytes!("../web/scatter.js")),
        "/full.js" => ("text/javascript", include_bytes!("../web/full.js")),
        "/coach.js" => ("text/javascript", include_bytes!("../web/coach.js")),
        "/hold.js" => ("text/javascript", include_bytes!("../web/hold.js")),
        "/loading.js" => ("text/javascript", include_bytes!("../web/loading.js")),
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
        // The game as an icon on the home screen of a phone, where it opens without the browser.
        "/app.webmanifest" => (
            "application/manifest+json",
            include_bytes!("../web/app.webmanifest"),
        ),
        "/icon-180.png" => ("image/png", include_bytes!("../web/icon-180.png")),
        "/icon-192.png" => ("image/png", include_bytes!("../web/icon-192.png")),
        "/icon-512.png" => ("image/png", include_bytes!("../web/icon-512.png")),
        "/meadow.png" => ("image/png", include_bytes!("../web/meadow.png")),
        "/relief.png" => ("image/png", include_bytes!("../web/relief.png")),
        "/dm.ttf" => ("font/ttf", include_bytes!("../web/dm.ttf")),
        _ => return say(req, 404, t!("server.not_found")),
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
    let mut browser = Process::new(if cfg!(windows) {
        "explorer.exe"
    } else {
        "xdg-open"
    });
    platform::hide(&mut browser);
    if let Err(e) = browser.arg(format!("{base}/")).spawn() {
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
                    println!("risorgimento is already running at {base}/");
                    open_browser(&base);
                    return Ok(None);
                }
            }
            Err(fs::TryLockError::Error(e)) => return Err(e),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::TimedOut,
        "Another risorgimento instance is still starting.",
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

/// The value after an option on the command line.
fn option(name: &str) -> Option<String> {
    std::env::args().skip_while(|a| a != name).nth(1)
}
fn flag(name: &str) -> bool {
    std::env::args().any(|a| a == name)
}
const HELP: &str = "\
risorgimento: the website, the games, the administration and their database in one file.

  risorgimento                    Play on this computer
  risorgimento --online           Let other computers connect
      --port 8123              Listen on another port (usually 8080)
      --no-open                Do not open a browser
  risorgimento --password NAME    Set a new password. NAME is admin or the email of an account
  risorgimento --admin EMAIL      Make an account an administrator
  risorgimento --backup           Save a copy of the database, also while the server runs
  risorgimento --restore FILE     Put a copy back. Stop the server first
  risorgimento --check            Try the keys of Firebase and Stripe in .env
  risorgimento --service          Print a systemd service that starts the server with Linux
                               and keeps it running. Options such as --port go along
  risorgimento --version          Say which version this is

The database and all saves are in the folder saves beside this file. With --data FOLDER,
which goes with every line above, they are in that folder, apart from the software.";
/// The build that GitHub published, or the development version of this computer.
const VERSION: &str = match option_env!("IV_BUILD") {
    Some(build) => build,
    None => "development version",
};

/// Ask for a new password without showing it, or read it from another program.
fn secret() -> io::Result<String> {
    let terminal = io::stdin().is_terminal();
    let echo = |on: &str| {
        if terminal && cfg!(unix) {
            let _ = Process::new("stty").arg(on).status();
        }
    };
    if terminal {
        print!("New password, at least 12 characters: ");
        io::stdout().flush()?;
    }
    echo("-echo");
    let mut text = String::new();
    let read = io::stdin().read_line(&mut text);
    echo("echo");
    if terminal {
        println!();
    }
    read?;
    Ok(text.trim_end_matches(['\r', '\n']).to_owned())
}
/// The one-off jobs of the command line. None when the server should start.
fn task() -> Option<platform::Task> {
    use platform::Task;
    if let Some(who) = option("--admin") {
        return Some(Task::Appoint(who));
    }
    if let Some(who) = option("--password") {
        return Some(Task::Password(who, secret().expect("No password")));
    }
    if let Some(file) = option("--restore") {
        return Some(Task::Restore(file));
    }
    if flag("--check") {
        return Some(Task::Check);
    }
    flag("--backup").then_some(Task::Backup)
}
/// The folder for everything that has to outlive the software: the database and its copies, the
/// saves of the simulation, `.env` and changed price files. Without it they are beside this file.
fn data() -> Option<std::path::PathBuf> {
    option("--data").map(|folder| std::path::absolute(folder).expect("Invalid folder after --data"))
}
/// A systemd unit for this file, this folder and the user who asks.
fn service() -> io::Result<String> {
    let file = std::env::current_exe()?;
    let data = data();
    let folder = data.as_deref().or(file.parent()).unwrap_or(&file);
    let mut options = vec![];
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--data" {
            args.next();
            options.push(format!("--data \"{}\"", folder.display()));
        } else if arg != "--service" {
            options.push(arg);
        }
    }
    let user = Process::new("id").arg("-un").output()?.stdout;
    // Linux keeps the ports below 1024, such as 80 for the web, for programs with this right.
    let web = option("--port").is_some_and(|p| p.parse().is_ok_and(|p: u16| p < 1024));
    let right = if web {
        "AmbientCapabilities=CAP_NET_BIND_SERVICE\n"
    } else {
        ""
    };
    Ok(format!(
        "[Unit]
Description=risorgimento game server
After=network-online.target
Wants=network-online.target

[Service]
User={}
WorkingDirectory={}
ExecStart=\"{}\" --no-open {}
Restart=always
RestartSec=3
UMask=0077
NoNewPrivileges=true
{right}
[Install]
WantedBy=multi-user.target",
        String::from_utf8_lossy(&user).trim(),
        folder.display(),
        file.display(),
        options.join(" ")
    ))
}

fn main() {
    if flag("--help") || flag("-h") {
        return println!("{HELP}");
    }
    if flag("--version") {
        return println!("risorgimento {VERSION}");
    }
    if flag("--service") {
        return println!("{}", service().expect("Cannot describe the service"));
    }
    let requested = option("--port").map(|p| p.parse::<u16>().expect("Invalid port"));
    let port = requested.unwrap_or(PORT);
    let online = flag("--online");
    let data = data();
    let wasm: &'static [u8] = client().leak();
    if let Some(folder) = data {
        fs::create_dir_all(&folder)
            .and_then(|()| std::env::set_current_dir(&folder))
            .unwrap_or_else(|e| {
                eprintln!("Cannot use the folder {} ({e}).", folder.display());
                std::process::exit(1)
            });
    }
    versalis::catalog::load_files();
    language::load_files();
    // Each answer goes out in the language of its reader.
    language::speak_coded();
    let mut config = platform::Config::load(port, online);
    if let Some(task) = task() {
        match platform::perform(&config, task) {
            Ok(text) => println!("{text}"),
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
        // The address other computers use. Connecting a UDP socket sends no packet.
        let lan = std::net::UdpSocket::bind("0.0.0.0:0")
            .and_then(|s| s.connect("192.0.2.1:9").and(s.local_addr()))
            .map(|a| a.ip().to_string())
            .ok()
            .filter(|_| online);
        config.base = format!("http://{}:{port}", lan.as_deref().unwrap_or("127.0.0.1"));
    }
    if auto && port != PORT {
        println!("Port {PORT} is unavailable. Using port {port}.");
    }
    let server = Server::from_listener(listener, None).expect("Could not start HTTP server");
    let w = Arc::new(World::new(MAP));
    let portal = platform::Portal::start(config, w.clone());
    let simulator = simulator::Simulator::start(portal.config.clone(), w);
    println!("risorgimento • player portal at {}/", portal.config.base);
    println!("Administration: {}/admin", portal.config.base);
    if portal.config.public.is_none() {
        println!(
            "{}",
            if online {
                "Online: other computers can connect, also under any other name or address of this\n\
                one. Passwords travel without encryption. Use HTTPS on the internet, see README."
            } else {
                "Only this computer can connect. Start with --online to let others in."
            }
        );
    }
    if auto {
        fs::write(READY_PORT, port.to_string()).expect("Cannot publish the game address");
    }
    open_browser(&portal.config.base);
    for req in server.incoming_requests() {
        handle(req, wasm, port, online, &portal, &simulator)
    }
}
