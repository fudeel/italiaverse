//! The weather lens: the sky over every province, what it does to each kind of troops and the
//! forecast for the next day. The rules are in `src/weather.rs`.
use super::{art::icon, *};
use crate::{
    camp::FOOT,
    weather::{SLOT, WEATHERS, Weather},
};
use std::fmt::Write;

pub const ICONS: [&str; 5] = ["sun", "rain", "storm", "fog", "snow"];
/// Land colors of the lens. Each also differs in brightness.
pub const TONES: [&str; 5] = ["#dfe08f", "#3f8edb", "#5b3fa8", "#8fa0ad", "#f2f8ff"];
/// Slots of the forecast on the panel: one day.
const AHEAD: i64 = 8;

/// "+20%" with the sign players read as better or worse.
pub fn shift(pct: i64) -> String {
    format!("{}{}%", if pct < 0 { "−" } else { "+" }, pct.abs())
}
/// The colors of the lens.
pub fn legend() -> String {
    let mut s = String::from("<span class='key ties skies'>");
    for sky in WEATHERS {
        write!(
            s,
            "<span><i style='background:{}'></i>{}</span>",
            TONES[sky as usize],
            sky.name()
        )
        .unwrap()
    }
    s + "</span>"
}
/// The weather above a town on the lens.
pub fn badge(sky: Weather, dy: f32) -> String {
    let k = sky as usize;
    let (tone, ink) = (TONES[k], if k == 2 { "#d9ccff" } else { TONES[k] });
    format!(
        r##"<g class="skybadge" transform="translate(0 {dy})"><circle cy="-20" r="12" fill="#152331" stroke="{tone}" stroke-width="1.6"/><use href="#i-{}" x="-8" y="-28" width="16" height="16" color="{ink}"/></g>"##,
        ICONS[k]
    )
}
/// A percentage that is good or bad for the player, or a dash without a change.
fn effect(change: i64, good: bool) -> String {
    match change {
        0 => "<b>–</b>".into(),
        n => format!(
            "<b class='{}'>{}</b>",
            if good { "positive" } else { "negative" },
            shift(n)
        ),
    }
}
impl App {
    /// The panel of a province: its weather now, what that means for troops, and the forecast.
    pub fn skies(&self, i: usize) -> String {
        let g = &self.g;
        let sky = g.weather(i, g.now);
        // The minute this weather ends, if the forecast reaches that far.
        let first = g.now - g.now.rem_euclid(SLOT);
        let change = (1..=AHEAD)
            .map(|k| first + k * SLOT)
            .find(|&t| g.weather(i, t) != sky);
        let mut s = format!(
            "<div class='sky-now' data-sky='{}'>{}<div><b>{}</b><small>{}</small></div></div>",
            ICONS[sky as usize],
            icon(ICONS[sky as usize]),
            sky.name(),
            match change {
                Some(t) => format!("Until {} · then {}", time(t), g.weather(i, t).name()),
                None => "All day".into(),
            }
        );
        s += "<div class='forecast' aria-label='Forecast'>";
        for k in 0..AHEAD {
            let t = first + k * SLOT;
            let w = g.weather(i, t);
            write!(
                s,
                "<span title='{} · {}' data-sky='{}'><small>{}</small>{}</span>",
                time(t),
                w.name(),
                ICONS[w as usize],
                if k == 0 { "Now".into() } else { time(t) },
                icon(ICONS[w as usize])
            )
            .unwrap()
        }
        s += "</div><h3>What it does to troops</h3>";
        if sky == Weather::Clear {
            s += "<p class='tip'>Nothing. Everyone marches and fights as usual.</p>"
        }
        s += "<div class='sky-units'><span></span><small>On the road</small><small>Attacking</small>";
        for u in 0..BRANCHES {
            let march = sky.march()[u] - 100;
            let force = sky.strength()[u] as i64 - 100;
            write!(
                s,
                "<div title='{}'>{}<span>{}</span></div>{}{}",
                if FOOT[u] { "On foot" } else { "Vehicle" },
                barracks::model(MODELS[u]),
                UNITS[u],
                effect(march, march < 0),
                effect(force, force > 0)
            )
            .unwrap()
        }
        s += "</div><p class='tip'>On the road, + means a longer march. Garrisons fight from shelter, so the weather never changes their defense.</p>";
        if sky.sight(2) < 2 {
            write!(
                s,
                "<p class='tip'>{}Troops see one intersection less in this weather.</p>",
                icon("eye")
            )
            .unwrap()
        }
        let missing: Vec<_> = (0..BRANCHES)
            .filter(|&u| u > 2 && !self.trains(g.region, u))
            .map(|u| UNITS[u].to_lowercase())
            .collect();
        if !missing.is_empty() {
            write!(
                s,
                "<button class='row' data-action='open:research'>{}<div><b>Troops for bad weather</b><small>Research unlocks {}</small></div>{}</button>",
                icon("branch"),
                missing.join(" and "),
                icon("right")
            )
            .unwrap()
        }
        s
    }
}
