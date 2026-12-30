//! The real weather for the campaigns that follow it. MET Norway forecasts the sky of every
//! hour for any place, free for every use that names it. Its terms ask for few requests and a
//! client that says who it is, so the server asks once for everybody, a few times a day and only
//! while somebody plays such a campaign.
use super::*;
use std::sync::{
    LazyLock, RwLock,
    atomic::{AtomicI64, Ordering::Relaxed},
};
use versalis::{
    calendar::moment,
    weather::{Report, Weather, stations},
};

const HOUR: i64 = 3_600_000;
/// Outside of Scandinavia the forecast changes every six hours, and MET Norway asks clients to
/// wait at least half as long.
const REFRESH: i64 = 3 * HOUR;
const RETRY: i64 = HOUR / 4;
/// Hours of the past that the server keeps, for campaigns that nobody opened in the meantime.
const PAST: i64 = 10 * 24;
/// Hours ahead that a campaign knows.
const AHEAD: usize = 72;

static LATEST: LazyLock<RwLock<Report>> = LazyLock::new(Default::default);
/// When a campaign last looked at the real weather.
static WANTED: AtomicI64 = AtomicI64::new(0);

/// Give a campaign that follows the real weather the hours it lives in.
pub(super) fn follow(g: &mut Game) {
    if g.report.is_none() {
        return;
    }
    WANTED.store(now_ms(), Relaxed);
    let latest = LATEST.read().unwrap();
    if !latest.skies.is_empty() {
        g.report = Some(latest.part(g.date(g.now).div_euclid(60), AHEAD))
    }
}
/// The date of the newest forecast, for the administrators.
pub(super) fn newest() -> Option<i64> {
    Some(LATEST.read().unwrap().at).filter(|&at| at > 0)
}

/// What a symbol of MET Norway means in the game. The list is on
/// https://github.com/metno/weathericons.
fn meaning(symbol: &str) -> Option<Weather> {
    let name = symbol.split('_').next()?;
    let has = |word| name.contains(word);
    Some(match name {
        "clearsky" | "fair" | "partlycloudy" => Weather::Clear,
        "cloudy" => Weather::Cloudy,
        "fog" => Weather::Fog,
        _ if has("snow") || has("sleet") => Weather::Snow,
        _ if has("thunder") || has("heavyrain") => Weather::Storm,
        _ if has("rain") => Weather::Rain,
        _ => return None,
    })
}
/// The sky of every hour on the clocks of Italy. Far ahead a forecast has one for six hours.
fn hours(forecast: &Value) -> Vec<(i64, Weather)> {
    let mut all: Vec<(i64, Weather)> = vec![];
    for step in forecast["properties"]["timeseries"]
        .as_array()
        .into_iter()
        .flatten()
    {
        let sky = [("next_1_hours", 1), ("next_6_hours", 6)]
            .into_iter()
            .find_map(|(span, hours)| {
                let symbol = step["data"][span]["summary"]["symbol_code"].as_str()?;
                Some((meaning(symbol)?, hours))
            });
        let (Some(start), Some((sky, span))) = (step["time"].as_str().and_then(moment), sky) else {
            continue;
        };
        for k in 0..span {
            let hour = italian(start + k * HOUR) / 60;
            // The hour that Italy skips in spring.
            if all.last().is_some_and(|&(last, _)| last == hour - 2) {
                all.push((hour - 1, sky))
            }
            all.push((hour, sky))
        }
    }
    all
}
/// One request. Without somebody to write to, MET Norway may turn the server away when it asks
/// too much, so an administrator can leave an address in the settings.
fn ask(cfg: &Config, agent: &str, (lon, lat): (f32, f32)) -> Option<Value> {
    let output = web::curl(cfg.weather.split(':').next()?)
        .args(["--fail", "--compressed", "--user-agent", agent])
        .arg(format!("{}?lat={lat:.2}&lon={lon:.2}", cfg.weather))
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    let answer = output.status.success().then_some(output.stdout)?;
    serde_json::from_slice(&answer).ok()
}
/// Bring the report up to date. A station that does not answer keeps its last forecast.
fn refresh(db: &Connection, cfg: &Config) -> Result<bool> {
    let contact = settings::contact(db)?;
    let agent = format!("risorgimento/{} {contact}", env!("CARGO_PKG_VERSION"));
    let time = italian(now_ms());
    let from = time / 60 - PAST;
    let old = LATEST.read().unwrap().clone();
    let mut report = old.part(from, old.skies.iter().map(String::len).max().unwrap_or(0));
    let mut failed = 0;
    for (k, place) in stations().into_iter().enumerate() {
        match ask(cfg, agent.trim_end(), place).map(|v| hours(&v)) {
            Some(sky) if !sky.is_empty() => report.learn(k, &sky),
            _ if failed == 4 => return Ok(false),
            _ => failed += 1,
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    report.at = time;
    settings::write(db, "real_weather", &json!(report))?;
    *LATEST.write().unwrap() = report;
    Ok(true)
}
/// Keep the forecast fresh for as long as the server runs.
pub(super) fn watch(cfg: Arc<Config>) {
    let db = open(&cfg).expect("Cannot open weather database");
    if let Ok(Some(report)) = settings::read(&db, "real_weather") {
        *LATEST.write().unwrap() = report
    }
    std::thread::spawn(move || {
        let mut retry = 0;
        loop {
            std::thread::sleep(Duration::from_secs(1));
            let time = now_ms();
            let age = italian(time) - LATEST.read().unwrap().at;
            if time - WANTED.load(Relaxed) > 24 * HOUR
                || (0..REFRESH / 60_000).contains(&age)
                || time < retry
            {
                continue;
            }
            if !refresh(&db, &cfg).unwrap_or(false) {
                eprintln!("The weather service does not answer. The server tries again later.");
                retry = now_ms() + RETRY
            }
        }
    });
}

#[test]
fn a_forecast_becomes_a_report() {
    let step = |time: &str, span: &str, symbol: &str| json!({"time":time,"data":{span:{"summary":{"symbol_code":symbol}}}});
    let forecast = json!({"properties":{"timeseries":[
        step("2026-12-26T15:00:00Z", "next_1_hours", "lightrain"),
        step("2026-12-26T16:00:00Z", "next_1_hours", "partlycloudy_night"),
        step("2026-12-26T17:00:00Z", "next_6_hours", "cloudy"),
        step("2026-12-26T23:00:00Z", "next_6_hours", "a new symbol"),
        {"time":"2026-12-27T05:00:00Z","data":{}},
    ]}});
    let sky = hours(&forecast);
    let first = italian(moment("2026-12-26T15:00:00Z").unwrap()) / 60;
    assert_eq!(first % 24, 16);
    assert_eq!(
        sky[..2],
        [(first, Weather::Rain), (first + 1, Weather::Clear)]
    );
    assert_eq!(sky.len(), 8);
    assert!(sky[2..].iter().all(|x| x.1 == Weather::Cloudy));
    let mut r = Report {
        from: first - 1,
        ..Default::default()
    };
    r.learn(1, &sky);
    assert_eq!(r.skies, ["", "-10555555"]);
    assert_eq!(r.sky(1, first * 60 + 59), Some(Weather::Rain));
    for unknown in [(first - 1) * 60, (first - 5) * 60, (first + 8) * 60] {
        assert_eq!(r.sky(1, unknown), None);
    }
    assert_eq!(r.sky(0, first * 60), None);
    assert_eq!(r.part(first + 1, 3).skies, ["", "055"]);
    assert_eq!(r.part(first - 3, 4).skies, ["", "---1"]);
    // Italy skips an hour on 29 March.
    let spring =
        json!({"properties":{"timeseries":[step("2027-03-28T00:00:00Z", "next_6_hours", "fog")]}});
    let sky = hours(&spring);
    assert!(sky.windows(2).all(|x| x[1].0 == x[0].0 + 1) && sky.len() == 7);
}
#[test]
fn symbols_of_the_service() {
    for (symbol, sky) in [
        ("clearsky_day", Weather::Clear),
        ("fair_night", Weather::Clear),
        ("cloudy", Weather::Cloudy),
        ("lightrainshowers_day", Weather::Rain),
        ("heavyrain", Weather::Storm),
        ("rainshowersandthunder_day", Weather::Storm),
        ("heavysnowshowersandthunder_night", Weather::Snow),
        ("lightsleet", Weather::Snow),
        ("fog", Weather::Fog),
    ] {
        assert_eq!(meaning(symbol), Some(sky), "{symbol}");
    }
    assert_eq!(stations().len(), 122);
}
