//! Planned routes, passage rights and negotiation. Previews use the same rules as the host.
use super::{
    art::{crest, icon},
    *,
};
use crate::passage::{
    MAX_PASSAGE, PASSAGE_DAYS, Travel, WELCOME, municipalities, plural, request_cost,
};
use crate::shipping::Trip;
use std::fmt::Write;

impl App {
    /// The route being planned: a march in review or in flight under the cursor, or cargo.
    pub fn planned(&self) -> Option<(Travel, usize, usize)> {
        let g = &self.g;
        let troops = |from: usize, to: usize| {
            (from != to && g.owns(from)).then_some((
                Travel::Troops {
                    region: g.region,
                    target: (!g.owns(to)).then_some(to),
                },
                from,
                to,
            ))
        };
        match self.dialog.as_str() {
            "send" if self.mission.armed() => troops(self.source, self.selected),
            "exchange" => self.deal.map(|d| {
                let (a, b) = d.endpoints();
                let travel = Travel::Cargo {
                    region: d.region,
                    partner: d.partner,
                };
                (travel, a, b)
            }),
            "" if self.layer == 3 => self.aim.and_then(|(from, to)| troops(from, to)),
            _ => None,
        }
    }
    /// The force a plan moves: the one chosen, or the whole army of the province.
    fn marching_army(&self, from: usize) -> Army {
        if count(self.force) > 0 {
            self.force
        } else {
            self.g.camps[from].army
        }
    }
    fn minutes(&self, travel: Travel, from: usize, trip: &Trip) -> i64 {
        match travel {
            Travel::Cargo { .. } => trip.duration(self.g.rules.travel_pct),
            Travel::Troops { .. } => self.g.march_time(
                self.g.region,
                self.g.rules.marching(trip),
                self.marching_army(from),
            ),
        }
    }
    /// After an attack reaches the border: the road it occupies to the seat and the minutes
    /// until the province falls, None when the battle would be lost.
    fn conquest(
        &self,
        travel: Travel,
        from: usize,
        trip: &Trip,
    ) -> Option<(Vec<usize>, Option<i64>)> {
        let Travel::Troops {
            region,
            target: Some(t),
        } = travel
        else {
            return None;
        };
        let entry = *trip.stops.last()?;
        if self.w.areas[entry].province != t {
            return None;
        }
        let army = self.marching_army(from);
        let estimate = self.g.siege_estimate(&self.w, region, entry, army);
        Some((self.w.invasion(entry), estimate))
    }
    /// How long the conquest lasts once the attack reaches the border.
    pub fn conquest_note(&self, travel: Travel, from: usize, trip: &Trip, eta: i64) -> String {
        let Some((road, estimate)) = self.conquest(travel, from, trip) else {
            return String::new();
        };
        let capital = road
            .last()
            .is_some_and(|&a| self.w.occupation(a) == crate::siege::CAPITAL_MINUTES);
        let areas = format!(
            "{} to occupy{}",
            municipalities(road.len()),
            if capital {
                ", capital 12h"
            } else {
                ", seat 6h"
            }
        );
        match estimate {
            Some(m) => format!(
                "<small class='conquest'>{} Conquest takes {} more · {areas} · falls {} {}</small>",
                icon("flag"),
                duration(m),
                date(self.g.now + eta + m),
                time(self.g.now + eta + m)
            ),
            None => format!(
                "<small class='conquest'>{} Win the battle first · then {areas}</small>",
                icon("flag")
            ),
        }
    }
    /// Color of the leg that enters a comune: home roads, open foreign roads, the target or
    /// a trespass.
    fn leg_hue(&self, travel: Travel, area: usize, closed: &[usize]) -> &'static str {
        let province = self.w.areas[area].province;
        match travel {
            Travel::Cargo { .. } => "#68ffec",
            _ if closed.contains(&area) => "#ff6b6b",
            Travel::Troops {
                target: Some(t), ..
            } if t == province => "#ff9b78",
            _ if self.g.owns(province) => "#9af0ca",
            _ => "#c9b8ff",
        }
    }
    /// Draw the whole planned road, start to finish. Legs that trespass turn red.
    pub fn route_view(&self) {
        let mut line = String::new();
        let mut closures = String::new();
        if let Some((travel, from, to)) = self.planned() {
            let (trip, closed) = self.g.march_route(&self.w, from, to, travel);
            let z = 1. / self.scale;
            let point = |a: usize| {
                let (x, y) = self.spot(a);
                format!("{x:.2} {y:.2}")
            };
            let mut d = format!("M{}", point(trip.stops[0]));
            let mut runs: Vec<(&str, String)> = vec![];
            for leg in trip.stops.windows(2) {
                let hue = self.leg_hue(travel, leg[1], &closed);
                let to = point(leg[1]);
                write!(d, "L{to}").unwrap();
                match runs.last_mut() {
                    Some((h, run)) if *h == hue => write!(run, "L{to}").unwrap(),
                    _ => runs.push((hue, format!("M{}L{to}", point(leg[0])))),
                }
            }
            write!(
                line,
                r##"<path d="{d}" stroke="#08192b" stroke-width="7" stroke-opacity=".85"/>"##
            )
            .unwrap();
            for (hue, run) in runs {
                write!(line,r##"<path class="tracked-path" d="{run}" stroke="{hue}" stroke-linecap="round" stroke-width="3.6" stroke-dasharray=".1 9"/>"##).unwrap();
            }
            for &a in &closed {
                write!(closures,r##"<path d="{}" fill-rule="evenodd" fill="url(#closed)" stroke="#ff6b6b" stroke-width="1.6" vector-effect="non-scaling-stroke"/>"##,super::map::area_path(&self.w,a)).unwrap();
                let (x, y) = self.spot(a);
                write!(line,r##"<g transform="translate({x} {y}) scale({z})"><title>{} · {} · no passage</title><circle r="8" fill="#3a0d16" stroke="#ff6b6b" stroke-width="2.4"/><path d="M-4 0H4" stroke="#ff6b6b" stroke-width="3"/></g>"##,self.w.areas[a].name,REGIONS[self.g.area_owner(&self.w,a)]).unwrap();
            }
            let minutes = self.minutes(travel, from, &trip);
            let eta = duration(minutes);
            // An attack halts at the border, then occupies its way to the seat.
            let mut fall = String::new();
            if let Some((road, estimate)) = self.conquest(travel, from, &trip) {
                let d: String = road
                    .iter()
                    .enumerate()
                    .map(|(j, &a)| format!("{}{}", if j == 0 { "M" } else { "L" }, point(a)))
                    .collect();
                let seat = *road.last().unwrap();
                let (x, y) = self.spot(seat);
                let tone = match estimate {
                    Some(m) => {
                        fall = format!(" · falls in {}", duration(minutes + m));
                        "#ffd38a"
                    }
                    None => {
                        fall = " · battle lost".into();
                        "#ff8f8f"
                    }
                };
                write!(line,r##"<path d="{d}" stroke="#08192b" stroke-width="6" stroke-opacity=".8"/><path d="{d}" stroke="{tone}" stroke-width="2.6" stroke-dasharray="5 6" stroke-linecap="round"/><g transform="translate({x} {y}) scale({z})"><title>{} · {} to occupy</title><circle r="8" fill="#2a1a10" stroke="{tone}" stroke-width="2.4"/><path d="M-3.5 -3.5L3.5 3.5M3.5 -3.5L-3.5 3.5" stroke="{tone}" stroke-width="2.4"/></g>"##,self.w.areas[seat].name,municipalities(road.len())).unwrap();
            }
            let (sx, sy) = self.spot(trip.stops[0]);
            let (x, y) = self.spot(*trip.stops.last().unwrap());
            let hue = self.leg_hue(travel, *trip.stops.last().unwrap(), &[]);
            let (label, tone) = match (travel, closed.len()) {
                (_, 0) => (format!("{eta}{fall}"), hue),
                (Travel::Cargo { .. }, n) => (format!("{} closed", municipalities(n)), "#ff8f8f"),
                (_, n) => (format!("{eta} · ⚠ {n} closed{fall}"), "#ff8f8f"),
            };
            let half = label.chars().count() as i32 * 4 + 10;
            write!(line,r##"<circle cx="{sx}" cy="{sy}" r="{}" fill="{hue}"/><g class="endpoint" transform="translate({x} {y}) scale({z})"><circle r="7" fill="{hue}" stroke="#0a1e2f" stroke-width="3"/><g transform="translate(0 -34)"><rect x="-{half}" y="-13" width="{}" height="26" rx="8" fill="#081d32" stroke="{tone}"/><text y="4" fill="{tone}">{label}</text></g></g>"##,5.*z,half*2).unwrap();
        }
        html("route", &line);
        html("closures", &closures);
    }
    /// Fit the whole planned route into the map. Plans dock over the inspector, beside it.
    pub fn frame_route(&mut self) {
        let Some((travel, from, to)) = self.planned() else {
            return;
        };
        let (trip, _) = self.g.march_route(&self.w, from, to, travel);
        let mut stops = trip.stops.clone();
        if let Some((road, _)) = self.conquest(travel, from, &trip) {
            stops.extend(road)
        }
        let points: Vec<Point> = stops.iter().map(|&a| self.spot(a)).collect();
        self.frame(&points);
        self.view();
        self.labels();
        self.movement()
    }
    fn stops(&self, trip: &Trip, closed: &[usize]) -> String {
        let g = &self.g;
        trip.stops
            .iter()
            .map(|&a| {
                let owner = g.area_owner(&self.w, a);
                let class = if closed.contains(&a) {
                    "closed"
                } else if owner == g.region {
                    "own"
                } else {
                    "foreign"
                };
                format!(
                    r#"<span class="{class}" title="{}">{}</span>"#,
                    REGIONS[owner], self.w.areas[a].name
                )
            })
            .collect::<Vec<_>>()
            .join("<i>›</i>")
    }
    /// Route summary for the march plan: time, distance and arrival. Troops may still cross
    /// closed comuni, as a trespass. An attack arrives at the border and adds its conquest.
    pub fn route_card(&self, travel: Travel, from: usize, trip: &Trip, closed: &[usize]) -> String {
        let g = &self.g;
        let eta = self.minutes(travel, from, trip);
        let mut abroad: Vec<&str> = vec![];
        for &a in &trip.stops {
            let owner = g.area_owner(&self.w, a);
            if owner != g.region && !abroad.contains(&REGIONS[owner]) {
                abroad.push(REGIONS[owner])
            }
        }
        let ferries = match trip.crossings(&self.w) {
            0 => String::new(),
            1 => " · 1 ferry".into(),
            n => format!(" · {n} ferries"),
        };
        let mut s = format!(
            "<div class='itinerary{}'><div class='line'><b>{}</b><span>{} km{ferries}</span></div><small>Arrives {} {}{}</small>",
            if closed.is_empty() { "" } else { " warn" },
            duration(eta),
            trip.km,
            date(g.now + eta),
            time(g.now + eta),
            if abroad.is_empty() {
                String::new()
            } else {
                format!(" · via {}", abroad.join(", "))
            }
        );
        for (owner, areas) in g.closed_by_owner(&self.w, closed) {
            write!(
                s,
                "<small class='missing'>{} No passage · {} of {}</small>",
                icon("alert"),
                municipalities(areas.len()),
                REGIONS[owner]
            )
            .unwrap()
        }
        s += &self.conquest_note(travel, from, trip, eta);
        s += "</div>";
        s + &self.stop_list(trip, closed)
    }
    /// Every stop, folded away. The map already draws them.
    fn stop_list(&self, trip: &Trip, closed: &[usize]) -> String {
        format!(
            "<details class='stops'><summary>{}</summary><p>{}</p></details>",
            plural(trip.stops.len(), "stop"),
            self.stops(trip, closed)
        )
    }
    /// One passage request to every government whose comuni are closed.
    pub fn offers(&self, closed: &[usize]) -> String {
        self.g
            .closed_by_owner(&self.w, closed)
            .into_iter()
            .map(|(owner, areas)| self.passage_offer(owner, &areas))
            .collect()
    }
    /// The stops of a route, then one request to every owner whose comuni are closed.
    pub fn waypoints(&self, trip: &Trip, closed: &[usize]) -> String {
        self.stop_list(trip, closed) + &self.offers(closed)
    }
    /// One request to a government, with its expected answer.
    pub fn passage_offer(&self, owner: usize, areas: &[usize]) -> String {
        let g = &self.g;
        let r = g.region;
        let areas = &areas[..areas.len().min(MAX_PASSAGE)];
        let names = areas
            .iter()
            .map(|&a| self.w.areas[a].name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let score = g.passage_score(owner, r, areas.len());
        let reason = g.passage_check(&self.w, owner, areas).err();
        let list = areas
            .iter()
            .map(|a| a.to_string())
            .collect::<Vec<_>>()
            .join(",");
        let answer = if score >= WELCOME {
            "likely yes"
        } else {
            "likely no"
        };
        format!(
            "<button type='button' class='diplomat passage' data-action='passage:{owner}:{list}' title='{names}' {}>{}<span><b>Ask {} for passage</b><small>{} · {} influence · {PASSAGE_DAYS} days · {answer}</small>{}</span>{}{}</button>",
            if reason.is_some() { "disabled" } else { "" },
            crest(owner),
            REGIONS[owner],
            municipalities(areas.len()),
            request_cost(areas.len()).1,
            reason
                .map(|m| format!("<small class='missing'>{m}</small>"))
                .unwrap_or_default(),
            council::score(score),
            icon("right")
        )
    }
    /// Comuni of a province and the passage they give the commanding region: a summary, then
    /// every comune folded away.
    pub fn area_rights(&self, i: usize) -> String {
        let g = &self.g;
        let r = g.region;
        let place = &self.w.places[i];
        let owner = g.provinces[i].owner;
        let mut s = format!("<h3>Municipalities · {}</h3>", place.areas.len());
        let mut names = vec![];
        let mut closed = vec![];
        let mut guests: Vec<(usize, usize, i64)> = vec![];
        for &a in &place.areas {
            let class = if owner == r {
                for p in g.diplomacy.passage.iter() {
                    if p.area == a && g.passage_valid(&self.w, p) {
                        match guests.iter_mut().find(|v| v.0 == p.guest) {
                            Some(v) => (v.1, v.2) = (v.1 + 1, v.2.min(p.until)),
                            None => guests.push((p.guest, 1, p.until)),
                        }
                    }
                }
                "own"
            } else if let Some(t) = g.passage_until(&self.w, a, r) {
                match guests.first_mut() {
                    Some(v) => (v.1, v.2) = (v.1 + 1, v.2.min(t)),
                    None => guests.push((r, 1, t)),
                }
                "foreign"
            } else {
                closed.push(a);
                "closed"
            };
            names.push(format!(
                r#"<span class="{class}">{}</span>"#,
                self.w.areas[a].name
            ));
        }
        let datum = |label: &str, value: String, class: &str| {
            format!("<div class='datum'><span>{label}</span><b class='{class}'>{value}</b></div>")
        };
        if owner == r {
            if guests.is_empty() {
                s += &datum("Passage", "Closed to foreign troops".into(), "");
            }
            for (guest, n, until) in guests {
                s += &datum(
                    &format!("Open to {}", REGIONS[guest]),
                    format!("{n} · until {}", date(until)),
                    "positive",
                );
            }
        } else {
            if let Some(&(_, n, until)) = guests.first() {
                s += &datum(
                    "Open to you",
                    format!("{n} · until {}", date(until)),
                    "positive",
                );
            }
            if !closed.is_empty() {
                s += &datum("Closed", closed.len().to_string(), "negative");
            }
        }
        write!(
            s,
            "<details class='stops'><summary>{}</summary><p>{}</p></details>",
            municipalities(place.areas.len()),
            names.join(" ")
        )
        .unwrap();
        if owner != r && !closed.is_empty() {
            s += &self.passage_offer(owner, &closed)
        }
        s
    }
    /// Passage between the commanding region and another government, both ways.
    pub fn passage_ties(&self, b: usize) -> String {
        let g = &self.g;
        let a = g.region;
        let count = |owner: usize, guest: usize| {
            g.diplomacy
                .passage
                .iter()
                .filter(|p| p.owner == owner && p.guest == guest && g.passage_valid(&self.w, p))
                .count()
        };
        format!(
            "<h3>Passage</h3><div class='line'><span>Open to you</span><b>{}</b></div><div class='line'><span>Open to them</span><b>{}</b></div>",
            municipalities(count(b, a)),
            municipalities(count(a, b))
        )
    }
}
