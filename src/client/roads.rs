//! Planned routes, passage rights and negotiation. Previews use the same rules as the host.
use super::{
    art::crest,
    map::{ASSAULT, MARCH},
    peek::Peek,
    *,
};
use crate::passage::{MAX_PASSAGE, PASSAGE_DAYS, Travel, WELCOME, request_cost};
use crate::shipping::Trip;
use std::fmt::Write;

/// An open line through some points of the map.
fn way(points: &[Point]) -> String {
    let mut d = String::new();
    for (j, (x, y)) in points.iter().enumerate() {
        write!(d, "{}{x:.2} {y:.2}", if j == 0 { "M" } else { "L" }).unwrap()
    }
    d
}
impl App {
    pub(super) fn order_route(&self, o: &crate::game::Order) -> String {
        let from = o
            .trip
            .as_ref()
            .and_then(|t| t.stops.first())
            .copied()
            .unwrap_or_else(|| self.w.depot(o.from));
        let to = o.junction.unwrap_or_else(|| self.w.depot(o.to));
        format!("{} → {}", self.place(from), self.place(to))
    }
    /// The cargo route of the exchange being drafted.
    pub fn planned(&self) -> Option<(Travel, usize, usize)> {
        let d = self.deal.filter(|_| self.dialog == "exchange")?;
        let (a, b) = d.endpoints();
        let travel = Travel::Cargo {
            region: d.region,
            partner: d.partner,
        };
        Some((travel, a, b))
    }
    /// Color of the leg that enters an area: a trespass, an attack or a march, like the lines of
    /// troops on their way.
    fn leg_hue(attack: bool, area: usize, closed: &[usize]) -> &'static str {
        if closed.contains(&area) {
            "#ff6b6b"
        } else if attack {
            ASSAULT
        } else {
            MARCH
        }
    }
    /// Draw the whole planned road, start to finish. Legs that trespass turn red.
    pub fn route_view(&self) {
        let mut line = String::new();
        let mut closures = String::new();
        if let Some((travel, from, to)) = self.planned() {
            let (trip, closed) = self.g.march_route(&self.w, from, to, travel);
            let label = match closed.len() {
                0 => (duration(trip.duration(self.g.rules.travel_pct)), "#68ffec"),
                n => (t!("market.closed", t!("count.areas", n)), "#ff8f8f"),
            };
            let hue = |a: usize| {
                if closed.contains(&a) {
                    "#ff6b6b"
                } else {
                    "#68ffec"
                }
            };
            self.draw_road(&mut line, &trip, hue, label, 0.);
            self.draw_closed(&mut line, &mut closures, &closed);
        } else if let Some(p) = self.plan() {
            let mut label = duration(p.minutes);
            let mut tone = Self::leg_hue(p.attack, *p.trip.stops.last().unwrap(), &[]);
            let wall = self.g.neutral_wall(&self.w, self.g.region, &p.closed);
            if let Some((i, _)) = p.barred.as_ref().filter(|_| wall.is_none()) {
                let i = *i;
                let stands = !self.g.owns(i) && self.g.has_port(i);
                let why = if stands {
                    t!("roads.port_stands")
                } else {
                    t!("roads.no_port")
                };
                write!(label, " · {why}").unwrap();
                tone = "#ff8f8f"
            } else if !p.closed.is_empty() {
                write!(label, " · {}", t!("roads.no_passage")).unwrap();
                tone = "#ff8f8f"
            } else if let Some(b) = self.battle(&p) {
                if b.won() {
                    write!(label, " · {}", t!("roads.win", count(b.survivors))).unwrap();
                    tone = "#8df0b4";
                    if !self.w.junction(p.to) && crate::camp::humans(p.army) == 0 {
                        write!(label, ", {}", t!("roads.on_foot")).unwrap();
                        tone = "#ffd38a"
                    }
                } else {
                    write!(label, " · {}", t!("roads.defeat")).unwrap();
                    tone = "#ff8f8f"
                }
            }
            // A column starts between two stops, where it is now.
            let along = match p.source {
                super::command::Source::Column(id) => self.g.order(id).and_then(|o| {
                    let ([a, _], f) = o.leg(self.g.now)?;
                    Some(if p.trip.stops[0] == a { f } else { 1. - f })
                }),
                _ => None,
            };
            // Troops that attack where they stand take no road.
            if p.trip.stops.len() > 1 {
                let hue = |a: usize| Self::leg_hue(p.attack, a, &p.closed);
                self.draw_road(&mut line, &p.trip, hue, (label, tone), along.unwrap_or(0.))
            }
            if let Some((road, time)) = self.conquest(&p) {
                self.draw_conquest(
                    &mut line,
                    &road,
                    time.is_some() || self.battle(&p).is_none(),
                )
            }
            self.draw_closed(&mut line, &mut closures, &p.closed);
            write!(
                line,
                "<g data-origin='{}' data-destination='{}'/>",
                p.trip.stops[0], p.to
            )
            .unwrap()
        } else {
            self.peek_route(&mut line);
        }
        // The next step starts where the troops will be, so that place stands out all the time.
        if let Some(from) = self.source().and_then(|s| self.outlook(s)) {
            let (x, y) = self.spot(from.here);
            write!(line, r##"<g class="onward" transform="translate({x} {y}) scale({})"><circle class="wave" r="20"/><circle r="13"/><path d="M0 -20V-11M0 20V11M-20 0H-11M20 0H11"/><text x="-26" y="5">{}</text></g>"##, 1. / self.scale, t!("command.next_from_here")).unwrap()
        }
        html("route", &line);
        html("closures", &closures);
    }
    /// The way ahead of the troops under the pointer, with its end, its name and the time left.
    fn peek_route(&self, line: &mut String) -> Option<()> {
        let left = |end: i64| duration(end - self.g.now);
        let (d, end, hue, label) = match self.peek? {
            Peek::Column(id) => {
                let o = self.g.order(id)?;
                let (d, _, end, _) = self.course(o);
                let to = self.place(o.target(&self.w));
                let label = format!("{to} · {}", left(o.end));
                // An attack goes on from the border to the seat.
                let entry = o.trip.as_ref().and_then(|t| t.stops.last().copied());
                if let Some(a) = entry
                    && o.kind == Mission::Attack
                    && !self.w.junction(o.target(&self.w))
                    && self.w.areas[a].province == o.to
                {
                    self.draw_conquest(line, &self.w.invasion(a), true)
                }
                (d, end, self.march_hue(o), label)
            }
            Peek::Siege(i) => {
                let siege = self.g.sieges.iter().find(|s| s.province == i)?;
                let rest: Vec<Point> = siege.path[siege.taken..]
                    .iter()
                    .map(|&a| self.spot(a))
                    .collect();
                if rest.len() < 2 {
                    return None;
                }
                let city = self.w.places[i].city().to_owned();
                (way(&rest), *rest.last()?, ASSAULT, city)
            }
            Peek::Crew(from, to) => {
                let a = self.crew(from, to)?;
                let label = format!("{} · {}", self.w.places[to].city(), left(a.end));
                let ends = [self.at(from), self.at(to)];
                (way(&ends), ends[1], "#a9f9b9", label)
            }
            _ => return None,
        };
        write!(line, r##"<path d="{d}" stroke="#08192b" stroke-width="7" stroke-opacity=".85"/><path class="tracked-path" d="{d}" stroke="{hue}" stroke-linecap="round" stroke-width="3.6" stroke-dasharray=".1 9"/>"##).unwrap();
        self.draw_flag(line, end, hue, (&label, hue));
        Some(())
    }
    /// The end of a route and what waits there.
    fn draw_flag(&self, line: &mut String, (x, y): Point, hue: &str, (label, tone): (&str, &str)) {
        let half = label.chars().count() as i32 * 4 + 10;
        write!(line, r##"<g class="endpoint" transform="translate({x} {y}) scale({})"><circle r="7" fill="{hue}" stroke="#0a1e2f" stroke-width="3"/><g transform="translate(0 -34)"><rect x="-{half}" y="-13" width="{}" height="26" rx="8" fill="#081d32" stroke="{tone}"/><text y="4" fill="{tone}">{label}</text></g></g>"##, 1./self.scale, half*2).unwrap();
    }
    fn draw_road(
        &self,
        line: &mut String,
        trip: &Trip,
        hue: impl Fn(usize) -> &'static str,
        (label, tone): (String, &str),
        along: f32,
    ) {
        let z = 1. / self.scale;
        let mut points: Vec<Point> = trip.stops.iter().map(|&a| self.spot(a)).collect();
        let (a, b) = (points[0], points[1]);
        points[0] = (a.0 + (b.0 - a.0) * along, a.1 + (b.1 - a.1) * along);
        let point = |(x, y): Point| format!("{x:.2} {y:.2}");
        let mut d = format!("M{}", point(points[0]));
        let mut runs: Vec<(&str, String)> = vec![];
        for (leg, &area) in points.windows(2).zip(&trip.stops[1..]) {
            let hue = hue(area);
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
            write!(line, r##"<path class="tracked-path" d="{run}" stroke="{hue}" stroke-linecap="round" stroke-width="3.6" stroke-dasharray=".1 9"/>"##).unwrap();
        }
        let (sx, sy) = points[0];
        let end = hue(*trip.stops.last().unwrap());
        write!(
            line,
            r##"<circle cx="{sx}" cy="{sy}" r="{}" fill="{end}"/>"##,
            5. * z
        )
        .unwrap();
        self.draw_flag(line, *points.last().unwrap(), end, (&label, tone))
    }
    /// After the border an attack occupies its way to the seat.
    fn draw_conquest(&self, line: &mut String, road: &[usize], wins: bool) {
        let z = 1. / self.scale;
        let points: Vec<Point> = road.iter().map(|&a| self.spot(a)).collect();
        let d = way(&points);
        let (x, y) = *points.last().unwrap();
        let tone = if wins { ASSAULT } else { "#ff8f8f" };
        write!(line, r##"<path d="{d}" stroke="#08192b" stroke-width="6" stroke-opacity=".8"/><path d="{d}" stroke="{tone}" stroke-width="2.6" stroke-dasharray="5 6" stroke-linecap="round"/><g transform="translate({x} {y}) scale({z})"><circle r="8" fill="#2a1a10" stroke="{tone}" stroke-width="2.4"/><path d="M-3.5 -3.5L3.5 3.5M3.5 -3.5L-3.5 3.5" stroke="{tone}" stroke-width="2.4"/></g>"##).unwrap()
    }
    fn draw_closed(&self, line: &mut String, closures: &mut String, closed: &[usize]) {
        let z = 1. / self.scale;
        for &a in closed {
            let p = self.w.areas[a].province;
            // A harbor has no land to shade.
            if self.w.land(a) {
                write!(closures, r##"<use href="#a{a}" clip-path="url(#c{p})" fill="url(#closed)" stroke="#ff6b6b" stroke-width="1.6" vector-effect="non-scaling-stroke"/>"##).unwrap()
            }
            let (x, y) = self.spot(a);
            write!(line, r##"<g transform="translate({x} {y}) scale({z})"><title>{} · {} · {}</title><circle r="8" fill="#3a0d16" stroke="#ff6b6b" stroke-width="2.4"/><path d="M-4 0H4" stroke="#ff6b6b" stroke-width="3"/></g>"##, self.w.areas[a].name, REGIONS[self.g.area_owner(&self.w,a)], t!("roads.no_passage")).unwrap();
        }
    }
    /// Fit the whole planned route into the map. Plans dock over the inspector, beside it.
    pub fn frame_route(&mut self) {
        let Some((travel, from, to)) = self.planned() else {
            return;
        };
        let (trip, _) = self.g.march_route(&self.w, from, to, travel);
        let points: Vec<Point> = trip.stops.iter().map(|&a| self.spot(a)).collect();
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
                let sea = self.w.ground(a) == crate::areas::Ground::Sea;
                let class = if closed.contains(&a) {
                    "closed"
                } else if sea {
                    "sea"
                } else if owner == g.region {
                    "own"
                } else {
                    "foreign"
                };
                format!(
                    r#"<span class="{class}" title="{}">{}</span>"#,
                    if sea {
                        t!("roads.open_sea")
                    } else {
                        REGIONS[owner]
                    },
                    self.w.areas[a].name
                )
            })
            .collect::<Vec<_>>()
            .join("<i>›</i>")
    }
    /// Every stop, folded away. The map already draws them.
    fn stop_list(&self, trip: &Trip, closed: &[usize]) -> String {
        format!(
            "<details class='stops'><summary>{}</summary><p>{}</p></details>",
            t!("count.stops", trip.stops.len()),
            self.stops(trip, closed)
        )
    }
    /// One passage request to every government whose areas are closed.
    pub fn offers(&self, closed: &[usize]) -> String {
        self.g
            .closed_by_owner(&self.w, closed)
            .into_iter()
            .map(|(owner, areas)| self.passage_offer(owner, &areas))
            .collect()
    }
    /// The stops of a route, then one request to every owner whose areas are closed.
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
        let likely = g.passage_score(owner, r, areas.len()) >= WELCOME;
        let reason = g.passage_check(&self.w, owner, areas).err();
        let list = areas
            .iter()
            .map(|a| a.to_string())
            .collect::<Vec<_>>()
            .join(",");
        format!(
            "<button type='button' class='diplomat passage' data-action='passage:{owner}:{list}' title='{names} · {}' {}>{}<span><b>{}</b><small class='{}'>{}</small></span><strong>{}</strong></button>",
            t!("roads.open_days", PASSAGE_DAYS),
            if reason.is_some() { "disabled" } else { "" },
            crest(owner),
            t!("roads.ask_passage", REGIONS[owner]),
            if reason.is_none() && likely {
                "positive"
            } else {
                "missing"
            },
            reason.unwrap_or_else(|| if likely {
                t!("roads.they_will_probably_agree").into()
            } else {
                t!("roads.they_will_probably_refuse").into()
            }),
            t!("treaty.influence", request_cost(areas.len()).1)
        )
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
            "<h3>{}</h3><div class='line'><span>{}</span><b>{}</b></div><div class='line'><span>{}</span><b>{}</b></div>",
            t!("treaty.passage"),
            t!("roads.open_you"),
            t!("count.areas", count(b, a)),
            t!("roads.open_them"),
            t!("count.areas", count(a, b))
        )
    }
}
