//! Planned routes, passage rights and negotiation. Previews use the same rules as the host.
use super::{
    art::{crest, icon},
    *,
};
use crate::passage::{MAX_PASSAGE, PASSAGE_DAYS, Travel, WELCOME, plural, request_cost};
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
    fn minutes(&self, travel: Travel, from: usize, trip: &Trip) -> i64 {
        match travel {
            Travel::Cargo { .. } => trip.duration(self.g.rules.travel_pct),
            Travel::Troops { .. } => {
                let army = if count(self.force) > 0 {
                    self.force
                } else {
                    self.g.camps[from].army
                };
                march_minutes(self.g.rules.marching(trip), army)
            }
        }
    }
    /// Draw the best permitted route, or the corridor that still needs passage.
    pub fn route_view(&self) {
        let mut line = String::new();
        let mut closures = String::new();
        if let Some((travel, from, to)) = self.planned() {
            let (trip, closed) = self.g.route(&self.w, from, to, travel);
            let z = 1. / self.scale;
            let hue = match travel {
                Travel::Cargo { .. } => "#68ffec",
                Travel::Troops {
                    target: Some(_), ..
                } => "#ff9b78",
                _ => "#9af0ca",
            };
            let mut d = String::new();
            for (j, &a) in trip.stops.iter().enumerate() {
                let (x, y) = self.spot(a);
                write!(d, "{}{x:.2} {y:.2}", if j == 0 { "M" } else { "L" }).unwrap()
            }
            write!(line,r##"<path d="{d}" stroke="#08192b" stroke-width="7" stroke-opacity=".85"/><path class="tracked-path" d="{d}" stroke="{hue}" stroke-linecap="round" stroke-width="3.6" stroke-dasharray=".1 9"/>"##).unwrap();
            for &a in &closed {
                let p = self.w.areas[a].province;
                write!(closures,r##"<use href="#a{a}" clip-path="url(#c{p})" fill="url(#closed)" stroke="#ff6b6b" stroke-width="1.6" vector-effect="non-scaling-stroke"/>"##).unwrap();
                let (x, y) = self.spot(a);
                write!(line,r##"<g transform="translate({x} {y}) scale({z})"><title>{} · no passage</title><circle r="8" fill="#3a0d16" stroke="#ff6b6b" stroke-width="2.4"/><path d="M-4 0H4" stroke="#ff6b6b" stroke-width="3"/></g>"##,self.w.areas[a].name).unwrap();
            }
            let (sx, sy) = self.spot(trip.stops[0]);
            let (x, y) = self.spot(*trip.stops.last().unwrap());
            let (label, tone) = if closed.is_empty() {
                (duration(self.minutes(travel, from, &trip)), hue)
            } else {
                (
                    format!("{} without passage", plural(closed.len(), "area")),
                    "#ff8f8f",
                )
            };
            let half = label.chars().count() as i32 * 4 + 10;
            write!(line,r##"<circle cx="{sx}" cy="{sy}" r="{}" fill="{hue}"/><g class="endpoint" transform="translate({x} {y}) scale({z})"><circle r="7" fill="{hue}" stroke="#0a1e2f" stroke-width="3"/><g transform="translate(0 -34)"><rect x="-{half}" y="-13" width="{}" height="26" rx="8" fill="#081d32" stroke="{tone}"/><text y="4" fill="{tone}">{label}</text></g></g>"##,5.*z,half*2).unwrap();
        }
        html("route", &line);
        html("closures", &closures);
    }
    /// Fit the planned route into the map beside the dialog.
    pub fn frame_route(&mut self) {
        let Some((travel, from, to)) = self.planned() else {
            return;
        };
        let (trip, _) = self.g.route(&self.w, from, to, travel);
        let points: Vec<Point> = trip.stops.iter().map(|&a| self.spot(a)).collect();
        self.frame(&points);
        // Wide screens dock the planner over the inspector. Keep the route in the open map.
        if self.width >= 1100. && !self.dialog.is_empty() {
            let side = 500.;
            let (l, r) = points
                .iter()
                .fold((f32::MAX, f32::MIN), |(l, r), p| (l.min(p.0), r.max(p.0)));
            self.scale = self
                .scale
                .min((self.width - side - 140.) / (r - l).max(1.))
                .max(self.min_scale());
            self.center.0 = (l + r) * 0.5 + side * 0.5 / self.scale
        }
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
    /// Route summary for the march and exchange dialogs. A closed route offers negotiation.
    pub fn route_card(&self, travel: Travel, from: usize, trip: &Trip, closed: &[usize]) -> String {
        let g = &self.g;
        let mut s = String::from("<div class='itinerary'>");
        if closed.is_empty() {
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
            write!(s,"<div class='line'><b>Best route</b><span>{} km · {}</span></div><small>{}{ferries} · {} · arrival {} {}</small>",trip.km,duration(eta),plural(trip.stops.len(),"local area"),if abroad.is_empty(){"Your territory".into()}else{format!("Through {}",abroad.join(", "))},date(g.now+eta),time(g.now+eta)).unwrap();
        } else {
            s += "<div class='line'><b class='missing'>No permitted route</b></div><small>Areas without passage are impassable. Ask their owners to open the roads, then plan again.</small>";
        }
        s += "</div>";
        s + &self.waypoints(trip, closed)
    }
    /// The stops of a route, then one request to every owner whose areas are closed.
    pub fn waypoints(&self, trip: &Trip, closed: &[usize]) -> String {
        let mut s = format!("<p class='stops'>{}</p>", self.stops(trip, closed));
        for (owner, areas) in self.g.closed_by_owner(&self.w, closed) {
            s += &self.passage_offer(owner, &areas)
        }
        s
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
            "Expected to accept"
        } else {
            "Expected to refuse"
        };
        format!(
            "<button type='button' class='diplomat passage' data-action='passage:{owner}:{list}' {}>{}<span><b>Ask {} for passage</b><small>{} · {} influence · {PASSAGE_DAYS} days</small><small>{answer} · their opinion {:+}</small><small>{names}</small>{}</span>{}{}</button>",
            if reason.is_some() { "disabled" } else { "" },
            crest(owner),
            REGIONS[owner],
            plural(areas.len(), "local area"),
            request_cost(areas.len()).1,
            g.diplomacy.opinion[owner][r],
            reason
                .map(|m| format!("<small class='missing'>{m}</small>"))
                .unwrap_or_default(),
            council::score(score),
            icon("right")
        )
    }
    /// Local areas of a province with the passage each one gives the commanding region.
    pub fn area_rights(&self, i: usize) -> String {
        let g = &self.g;
        let r = g.region;
        let place = &self.w.places[i];
        let owner = g.provinces[i].owner;
        let mut s = format!("<h3>Local areas · {}</h3>", place.areas.len());
        for &a in &place.areas {
            let (status, class) = if owner == r {
                let guests: Vec<_> = g
                    .diplomacy
                    .passage
                    .iter()
                    .filter(|p| p.area == a && g.passage_valid(&self.w, p))
                    .map(|p| REGIONS[p.guest])
                    .collect();
                if guests.is_empty() {
                    ("Your roads".into(), "")
                } else {
                    (format!("Open to {}", guests.join(", ")), "positive")
                }
            } else if let Some(t) = g.passage_until(&self.w, a, r) {
                (format!("Passage until {}", date(t)), "positive")
            } else {
                ("Closed to you".into(), "negative")
            };
            write!(
                s,
                "<div class='datum'><span>{}<small>{}</small></span><b class='{class}'>{status}</b></div>",
                self.w.areas[a].name,
                plural(self.w.areas[a].roads.len(), "road")
            )
            .unwrap()
        }
        if owner != r {
            let closed: Vec<usize> = place
                .areas
                .iter()
                .copied()
                .filter(|&a| g.passage_until(&self.w, a, r).is_none())
                .collect();
            if closed.is_empty() {
                s += "<p>Your troops and cargo may cross this province.</p>"
            } else {
                s += &self.passage_offer(owner, &closed)
            }
        } else {
            s += "<p>Foreign troops and cargo need your passage to cross these areas.</p>"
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
            "<h3>Passage</h3><div class='line'><span>Their roads open to you</span><b>{}</b></div><div class='line'><span>Your roads open to them</span><b>{}</b></div>",
            plural(count(b, a), "local area"),
            plural(count(a, b), "local area")
        )
    }
}
