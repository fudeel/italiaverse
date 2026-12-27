//! The weather lens: the sky over every province and the forecast for the next day. What the
//! sky does to each kind of troops is in the Troops view. The rules are in `src/weather.rs`.
use super::{art::icon, ui::button, *};
use crate::{
    camp::FOOT,
    weather::{SLOT, WEATHERS, Weather},
};
use std::fmt::Write;

pub const ICONS: [&str; 6] = ["sun", "rain", "storm", "fog", "snow", "cloud"];
/// Land colors of the lens. Each also differs in brightness.
pub const TONES: [&str; 6] = [
    "#dfe08f", "#3f8edb", "#5b3fa8", "#8fa0ad", "#f2f8ff", "#b9c2a0",
];
/// Slots of the forecast on the panel: one day.
const AHEAD: i64 = 8;

/// "+20%" with the sign players read as better or worse.
pub fn shift(pct: i64) -> String {
    format!("{}{}%", if pct < 0 { "−" } else { "+" }, pct.abs())
}
/// The colors of the lens. Only the real weather has gray skies.
pub fn legend(real: bool) -> String {
    let mut s = String::from("<span class='key ties skies'>");
    for sky in WEATHERS
        .into_iter()
        .filter(|&sky| real || sky != Weather::Cloudy)
    {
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
    /// The panel of a province: its weather now and the forecast.
    pub fn skies(&self, i: usize) -> String {
        let g = &self.g;
        let sky = g.weather(i, g.now);
        // The minute this weather ends, if the forecast reaches that far.
        let slot = g.slot();
        let first = g.now - g.date(g.now).rem_euclid(slot);
        let change = (1..=AHEAD * SLOT / slot)
            .map(|k| first + k * slot)
            .find(|&t| g.weather(i, t) != sky);
        let mut s = format!(
            "<div class='sky-now' data-sky='{}'>{}<div><b>{}</b><small>{}</small></div></div>",
            ICONS[sky as usize],
            icon(ICONS[sky as usize]),
            sky.name(),
            match change {
                Some(t) => format!(
                    "{} · {}",
                    t!("sky.until", time(g, t)),
                    t!("sky.then", g.weather(i, t).name())
                ),
                None => t!("sky.all_day").into(),
            }
        );
        s += &format!("<div class='forecast' aria-label='{}'>", t!("sky.forecast"));
        for k in 0..AHEAD {
            let t = first + k * SLOT;
            let w = g.weather(i, t);
            write!(
                s,
                "<span title='{} · {}' data-sky='{}'><small>{}</small>{}</span>",
                time(g, t),
                w.name(),
                ICONS[w as usize],
                if k == 0 {
                    t!("sky.now").into()
                } else {
                    time(g, t)
                },
                icon(ICONS[w as usize])
            )
            .unwrap()
        }
        s += "</div>";
        if let Some(report) = &g.report {
            s += &format!(
                "<p class='tip'>{}</p>",
                match g.reported(i, g.date(g.now)) {
                    Some(_) => t!(
                        "sky.real",
                        time(g, report.at - g.epoch),
                        "<a href='https://www.met.no/en' target='_blank' rel='noopener'>MET Norway</a>"
                    ),
                    None => t!("sky.not_real_now").into(),
                }
            )
        }
        s
    }
    /// What the weather of a province does to the troops there, a page of the Army tab.
    pub fn elements(&self, i: usize) -> String {
        let g = &self.g;
        let sky = g.weather(i, g.now);
        let mut s = format!("<h3>{} · {}</h3>", t!("sky.what_does_troops"), sky.name());
        if sky.fair() {
            s += &format!(
                "<p class='tip'>{}</p>",
                t!("sky.nothing_everyone_marches_fights")
            )
        }
        s += &format!(
            "<div class='sky-units'><span></span><small>{}</small><small>{}</small><small>{}</small>",
            t!("command.march_2"),
            t!("word.attack"),
            t!("sky.sight")
        );
        for u in 0..BRANCHES {
            let march = sky.march()[u] - 100;
            let force = sky.strength()[u] as i64 - 100;
            let (range, fair) = (sky.sight()[u], Weather::Clear.sight()[u]);
            write!(
                s,
                "<div title='{}'>{}<span>{}</span></div>{}{}<b class='{}'>{range}</b>",
                if FOOT[u] {
                    t!("sky.foot")
                } else {
                    t!("sky.vehicle")
                },
                barracks::model(MODELS[u]),
                unit(u),
                effect(march, march < 0),
                effect(force, force > 0),
                if range < fair { "negative" } else { "" }
            )
            .unwrap()
        }
        s += &format!(
            "</div><p class='tip'>{}</p>",
            t!("sky.march_means_more_time")
        );
        let missing: Vec<_> = (0..BRANCHES)
            .filter(|&u| u > 2 && !self.trains(g.region, u))
            .map(|u| t!("word.lower", unit(u)))
            .collect();
        if !missing.is_empty() {
            write!(
                s,
                "<button class='row' data-action='open:research'>{}<div><b>{}</b><small>{}</small></div>{}</button>",
                icon("branch"),
                t!("sky.troops_bad_weather"),
                t!("sky.research_unlocks", missing
.into_iter()
.reduce(|a, b| t!("sky.and", a, b))
.unwrap_or_default()),
                icon("right")
            )
            .unwrap()
        }
        s + &button("tab:3", "swords", t!("word.back"), "secondary")
    }
}
