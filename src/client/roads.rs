//! Planned routes, passage rights and negotiation. Previews use the same rules as the host.
use super::{art::crest, *};
use crate::passage::{MAX_PASSAGE, PASSAGE_DAYS, Travel, WELCOME, plural, request_cost};
use crate::shipping::Trip;
use std::fmt::Write;

impl App {
    pub(super) fn order_route(&self, o: &crate::game::Order) -> String {
        let junction = |a: usize| format!("{} #{a}", self.w.areas[a].name);
        let from = o
            .trip
            .as_ref()
            .and_then(|t| t.stops.first())
            .copied()
            .filter(|&a| self.w.junction(a))
            .map_or_else(|| self.w.places[o.from].city().to_owned(), junction);
        let to = o
            .junction
            .map_or_else(|| self.w.places[o.to].city().to_owned(), junction);
        format!("{from} → {to}")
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
    /// Color of the leg that enters an area: home roads, open foreign roads, the target or
    /// a trespass.
    fn leg_hue(&self, target: Option<usize>, area: usize, closed: &[usize]) -> &'static str {
        let province = self.w.areas[area].province;
        if closed.contains(&area) {
            "#ff6b6b"
        } else if target == Some(province) {
            "#ff9b78"
        } else if self.g.owns(province) {
            "#9af0ca"
        } else {
            "#c9b8ff"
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
                n => (format!("{} closed", plural(n, "area")), "#ff8f8f"),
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
            let target = p.attack.then(|| self.w.areas[p.to].province);
            let mut label = duration(p.minutes);
            let mut tone = self.leg_hue(target, *p.trip.stops.last().unwrap(), &[]);
            if !p.closed.is_empty() {
                label += " · no passage";
                tone = "#ff8f8f"
            } else if let Some(b) = self.battle(&p) {
                if b.won() {
                    write!(label, " · win, {} left", count(b.survivors)).unwrap();
                    tone = "#8df0b4"
                } else {
                    label += " · defeat";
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
            let hue = |a: usize| self.leg_hue(target, a, &p.closed);
            self.draw_road(&mut line, &p.trip, hue, (label, tone), along.unwrap_or(0.));
            if let Some((road, time)) = self.conquest(&p) {
                self.draw_conquest(&mut line, &road, time.is_some())
            }
            self.draw_closed(&mut line, &mut closures, &p.closed);
            write!(
                line,
                "<g data-origin='{}' data-destination='{}'/>",
                p.trip.stops[0], p.to
            )
            .unwrap()
        }
        html("route", &line);
        html("closures", &closures);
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
            write!(line,r##"<path class="tracked-path" d="{run}" stroke="{hue}" stroke-linecap="round" stroke-width="3.6" stroke-dasharray=".1 9"/>"##).unwrap();
        }
        let (sx, sy) = points[0];
        let (x, y) = *points.last().unwrap();
        let end = hue(*trip.stops.last().unwrap());
        let half = label.chars().count() as i32 * 4 + 10;
        write!(line,r##"<circle cx="{sx}" cy="{sy}" r="{}" fill="{end}"/><g class="endpoint" transform="translate({x} {y}) scale({z})"><circle r="7" fill="{end}" stroke="#0a1e2f" stroke-width="3"/><g transform="translate(0 -34)"><rect x="-{half}" y="-13" width="{}" height="26" rx="8" fill="#081d32" stroke="{tone}"/><text y="4" fill="{tone}">{label}</text></g></g>"##,5.*z,half*2).unwrap();
    }
    /// After the border an attack occupies its way to the seat.
    fn draw_conquest(&self, line: &mut String, road: &[usize], wins: bool) {
        let z = 1. / self.scale;
        let mut d = String::new();
        for (j, &a) in road.iter().enumerate() {
            let (x, y) = self.spot(a);
            write!(d, "{}{x:.2} {y:.2}", if j == 0 { "M" } else { "L" }).unwrap()
        }
        let (x, y) = self.spot(*road.last().unwrap());
        let tone = if wins { "#ffd38a" } else { "#ff8f8f" };
        write!(line,r##"<path d="{d}" stroke="#08192b" stroke-width="6" stroke-opacity=".8"/><path d="{d}" stroke="{tone}" stroke-width="2.6" stroke-dasharray="5 6" stroke-linecap="round"/><g transform="translate({x} {y}) scale({z})"><circle r="8" fill="#2a1a10" stroke="{tone}" stroke-width="2.4"/><path d="M-3.5 -3.5L3.5 3.5M3.5 -3.5L-3.5 3.5" stroke="{tone}" stroke-width="2.4"/></g>"##).unwrap()
    }
    fn draw_closed(&self, line: &mut String, closures: &mut String, closed: &[usize]) {
        let z = 1. / self.scale;
        for &a in closed {
            let p = self.w.areas[a].province;
            write!(closures,r##"<use href="#a{a}" clip-path="url(#c{p})" fill="url(#closed)" stroke="#ff6b6b" stroke-width="1.6" vector-effect="non-scaling-stroke"/>"##).unwrap();
            let (x, y) = self.spot(a);
            write!(line,r##"<g transform="translate({x} {y}) scale({z})"><title>{} · {} · no passage</title><circle r="8" fill="#3a0d16" stroke="#ff6b6b" stroke-width="2.4"/><path d="M-4 0H4" stroke="#ff6b6b" stroke-width="3"/></g>"##,self.w.areas[a].name,REGIONS[self.g.area_owner(&self.w,a)]).unwrap();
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
    /// Every stop, folded away. The map already draws them.
    fn stop_list(&self, trip: &Trip, closed: &[usize]) -> String {
        format!(
            "<details class='stops'><summary>{}</summary><p>{}</p></details>",
            plural(trip.stops.len(), "stop"),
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
            "<button type='button' class='diplomat passage' data-action='passage:{owner}:{list}' title='{names} · open for {PASSAGE_DAYS} days' {}>{}<span><b>Ask {} for passage</b><small class='{}'>{}</small></span><strong>{} influence</strong></button>",
            if reason.is_some() { "disabled" } else { "" },
            crest(owner),
            REGIONS[owner],
            if reason.is_none() && likely {
                "positive"
            } else {
                "missing"
            },
            reason.unwrap_or_else(|| if likely {
                "They will probably agree".into()
            } else {
                "They will probably refuse".into()
            }),
            request_cost(areas.len()).1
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
            "<h3>Passage</h3><div class='line'><span>Open to you</span><b>{}</b></div><div class='line'><span>Open to them</span><b>{}</b></div>",
            plural(count(b, a), "area"),
            plural(count(a, b), "area")
        )
    }
}
