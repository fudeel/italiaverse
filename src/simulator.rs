//! The test simulation at /admin/game-simulation: one campaign of its own, apart from the games
//! of the players, where administrators try anything. Everybody who can open it controls the
//! clock and the tools. It runs on its own thread, so skipping a year holds up no player.
use crate::{header, platform, reader, reply, say};
use std::{
    collections::{BTreeMap, HashMap},
    fs, io,
    path::Path,
    sync::{Arc, mpsc},
    time::{Duration, Instant},
};
use tiny_http::{Method, Request};
use versalis::{
    calendar::italian,
    game::{Command, Game, SAVE_VERSION, Scale},
    geo::World,
    language::{self, Language},
    setup::Setup,
    t,
};

const SAVE: &str = "saves/admin.json";
const PLAYERS: &str = "saves/players.json";
/// Browsers that asked this recently show as online.
const ONLINE: Duration = Duration::from_secs(6);

/// Browsers and the regions they command. Their tokens tell the browsers of an administrator
/// apart. They open nothing without the sign-in.
#[derive(Default)]
struct Seats {
    tokens: BTreeMap<String, usize>,
    seen: HashMap<String, Instant>,
}
impl Seats {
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
        if let Err(e) = fs::write(PLAYERS, serde_json::to_vec(&self.tokens).unwrap()) {
            eprintln!("Could not save the seats of the simulation: {e}");
        }
    }
    fn online(&self, r: usize) -> bool {
        self.tokens
            .iter()
            .any(|(t, &s)| s == r && self.seen.get(t).is_some_and(|at| at.elapsed() < ONLINE))
    }
    /// Any region without an open browser can be taken, also one that was played before.
    fn free(&self, g: &Game, r: usize) -> bool {
        r < 20 && g.active_region(r) && !(g.human(r) && self.online(r))
    }
    /// Hand a region to a browser, releasing whatever it held before.
    fn assign(&mut self, token: &str, r: usize) {
        self.tokens.retain(|t, s| t != token && *s != r);
        self.tokens.insert(token.to_owned(), r);
        self.seen.insert(token.to_owned(), Instant::now());
    }
    fn lobby(&self, g: &Game) -> Vec<u8> {
        let regions: Vec<_> = (0..20)
            .map(|r| {
                serde_json::json!({
                    "provinces": g.provinces.iter().filter(|p| p.owner == r).count(),
                    "player": g.player(r).map(|s| s.name.clone()),
                    "free": self.free(g, r),
                })
            })
            .collect();
        serde_json::to_vec(&serde_json::json!({"lobby": true, "regions": regions, "result": g.victory.result, "units": g.scale == Scale::Units}))
            .unwrap()
    }
    /// The world from one seat, with who is online now.
    fn view(&self, g: &Game, w: &World, r: usize, reader: &Language) -> Vec<u8> {
        let mut v = g.look(w, r);
        for s in &mut v.players {
            s.online = self.online(s.region);
        }
        v.read(reader);
        serde_json::to_vec(&v).unwrap()
    }
}

pub struct Simulator(mpsc::Sender<Request>);
impl Simulator {
    pub fn start(config: Arc<platform::Config>, w: Arc<World>) -> Self {
        let (queue, requests) = mpsc::channel();
        std::thread::spawn(move || run(&config, &w, &requests));
        Self(queue)
    }
    pub fn submit(&self, req: Request) {
        if let Err(mpsc::SendError(req)) = self.0.send(req) {
            let text = t!("simulator.simulation_stopped_restart_server");
            say(req, 503, text);
        }
    }
}
fn run(config: &Arc<platform::Config>, w: &World, requests: &mpsc::Receiver<Request>) {
    language::speak_coded();
    let guard = platform::Guard::new(config.clone());
    let mut g = load(w);
    let mut seats = Seats::load(&g);
    let mut last = Instant::now();
    let mut saved = last;
    let mut fraction = 0.;
    loop {
        let req = match requests.recv_timeout(Duration::from_millis(100)) {
            Ok(req) => Some(req),
            Err(mpsc::RecvTimeoutError::Timeout) => None,
            Err(mpsc::RecvTimeoutError::Disconnected) => return,
        };
        let now = Instant::now();
        fraction += (now - last).as_secs_f64() * 10. * g.speed as f64;
        last = now;
        if fraction >= 1. {
            let dt = fraction.floor() as i64;
            fraction -= dt as f64;
            g.tick(w, dt);
            if saved.elapsed().as_secs() >= 2 || g.speed == 0 {
                if let Err(e) = save(&g) {
                    eprintln!("Save failed, pausing the simulation: {e}");
                    g.speed = 0
                }
                saved = now;
            }
        }
        if let Some(req) = req {
            handle(req, &mut g, &mut seats, w, &guard, config)
        }
    }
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
/// The date and the time that Italy has now.
fn today() -> i64 {
    italian((moment() / 1_000_000) as i64)
}
fn new(w: &World, r: usize) -> Game {
    let mut g = Game::with(w, r, &Setup::default()).expect("the default start is valid");
    g.begin(today());
    g
}
fn load(w: &World) -> Game {
    let saved = Path::new(SAVE).exists().then(|| open(w));
    let mut g = match saved {
        Some(Ok(g)) => g,
        // The players must not wait for a damaged test campaign.
        Some(Err(e)) => {
            let e = language::current().read(&e);
            eprintln!("The simulation cannot open its save ({e}). It starts again.");
            let _ = fs::rename(SAVE, "saves/admin-damaged.json");
            new(w, 11)
        }
        None => new(w, 11),
    };
    g.settle_climate(moment());
    g.settle_cipher(moment());
    g.open_market(w);
    g.speed = 0;
    g
}
fn open(w: &World) -> Result<Game, String> {
    let text = fs::read(SAVE).map_err(|e| e.to_string())?;
    let mut g: Game = serde_json::from_slice(&text).map_err(|e| e.to_string())?;
    if g.version < SAVE_VERSION {
        let backup = format!("saves/admin-v{}.backup.json", g.version);
        if !Path::new(&backup).exists() {
            fs::copy(SAVE, backup).map_err(|e| e.to_string())?;
        }
    }
    g.migrate(w)?;
    Ok(g)
}
/// Browsers name themselves with a random token kept in local storage.
fn token(req: &Request) -> Option<String> {
    let t = header(req, "X-Player");
    ((16..=64).contains(&t.len()) && t.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-'))
        .then(|| t.to_owned())
}
/// Run one command from a seat. Returns the new world or the reason it failed.
fn command(
    g: &Game,
    w: &World,
    seats: &mut Seats,
    token: &str,
    seat: Option<usize>,
    cmd: Command,
) -> Result<(Game, usize), (u16, String)> {
    let refuse = |code: u16, msg: &str| Err((code, msg.to_owned()));
    let mut next = g.clone();
    let Some(r) = seat else {
        let Command::Join { region, name } = cmd else {
            return refuse(401, t!("simulator.choose_region_first"));
        };
        if !seats.free(g, region) {
            return refuse(409, t!("simulator.another_browser_commands_region"));
        }
        next.players.retain(|s| s.region != region);
        next.seat(region, &name, true).map_err(|e| (422, e))?;
        if g.players.is_empty() {
            next.region = region;
        }
        seats.assign(token, region);
        return Ok((next, region));
    };
    match cmd {
        Command::Join { .. } => refuse(409, t!("simulator.you_already_command_region")),
        Command::Switch(n) => {
            if n == r {
                return refuse(409, t!("simulator.you_already_command_region_2"));
            }
            if !seats.free(g, n) {
                return refuse(409, t!("simulator.another_browser_commands_region_2"));
            }
            let name = g.player(r).map_or("Host".into(), |s| s.name.clone());
            next.unseat(r);
            next.players.retain(|s| s.region != n);
            next.region = r;
            next.apply(w, Command::Switch(n)).map_err(|e| (422, e))?;
            next.seat(n, &name, true).map_err(|e| (422, e))?;
            if g.region != r {
                next.region = g.region;
            }
            seats.assign(token, n);
            Ok((next, n))
        }
        Command::Reset(n) => {
            next.apply(w, Command::Reset(n)).map_err(|e| (422, e))?;
            next.begin(today());
            next.open_market(w);
            next.seat(n, g.player(r).map_or("Host", |p| &p.name), true)
                .map_err(|e| (422, e))?;
            seats.tokens.clear();
            seats.assign(token, n);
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
    seats: &mut Seats,
    w: &World,
    guard: &platform::Guard,
    config: &platform::Config,
) {
    if !guard.admits(&req) {
        let text = t!("simulator.sign_as_administrator_open");
        return say(req, 403, text);
    }
    let token = token(&req);
    let seat = token
        .as_ref()
        .and_then(|t| seats.tokens.get(t))
        .copied()
        .filter(|&r| g.human(r));
    if let (Some(t), Some(_)) = (&token, seat) {
        seats.seen.insert(t.clone(), Instant::now());
    }
    let order = req.url() == "/api/command";
    match (req.method(), order) {
        (Method::Get, false) => {
            return match seat {
                Some(r) => {
                    let view = seats.view(g, w, r, reader(&req));
                    reply(req, 200, "application/json", &view)
                }
                None => reply(req, 401, "application/json", &seats.lobby(g)),
            };
        }
        (Method::Post, true) => (),
        _ => return say(req, 405, t!("simulator.unsupported_method")),
    }
    if !platform::same_origin(&req, config)
        || header(&req, "Content-Type") != "application/json"
        || req.body_length().unwrap_or(16385) > 16384
    {
        return say(req, 403, t!("simulator.json_commands_from_page"));
    }
    let Some(t) = token else {
        return say(req, 401, t!("simulator.reload_page_join"));
    };
    let Ok(cmd) = serde_json::from_reader::<_, Command>(req.as_reader()) else {
        return say(req, 400, t!("simulator.invalid_command"));
    };
    let (next, r) = match command(g, w, seats, &t, seat, cmd) {
        Ok(done) => done,
        Err((code, e)) => return say(req, code, &e),
    };
    if let Err(e) = save(&next) {
        eprintln!("Save failed: {e}");
        return say(req, 500, t!("simulator.save_failed_command_rolled"));
    }
    seats.tokens.retain(|_, s| next.human(*s));
    seats.save();
    *g = next;
    let view = seats.view(g, w, r, reader(&req));
    reply(req, 200, "application/json", &view)
}
