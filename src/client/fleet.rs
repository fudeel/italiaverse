//! The inspector and the map use the same timed legs as the simulation.
use super::{art::icon, ui::button, *};
use crate::shipping::Shipment;
use std::fmt::Write;

const RIGS: [&str; 5] = [
    "Refrigerated truck",
    "Wood hauler",
    "Stone tipper",
    "Armored gold truck",
    "Cargo ferry",
];
pub fn vehicle(k: usize) -> String {
    format!(
        r##"<svg class="rig" viewBox="-65 -58 130 82" aria-hidden="true"><use href="#rig{k}-1"/></svg>"##
    )
}
fn load(s: &Shipment, gold: bool) -> String {
    if gold {
        format!("{} gold", number(s.quote.proceeds(s.deal)))
    } else {
        format!("{} {}", number(s.deal.amount), SUPPLIES[s.deal.good])
    }
}
fn ends(s: &Shipment, gold: bool) -> (usize, usize) {
    let (a, b) = s.deal.endpoints();
    if gold { (b, a) } else { (a, b) }
}
impl App {
    pub fn follow(&mut self, id: u32, gold: bool) {
        if let Some(s) = self
            .g
            .trade
            .shipments
            .iter()
            .find(|s| s.id == id && s.visible(self.g.region))
        {
            self.show = true;
            self.node = None;
            self.tracking = Some((id, gold && !s.deal.domestic()));
            self.economy_tab = 1;
            self.goods = Some(s.deal.good);
            self.frame_shipment();
            self.view()
        } else {
            notice("This shipment has already arrived.")
        }
    }
    pub fn frame_shipment(&mut self) {
        let Some((id, _)) = self.tracking else { return };
        let Some(s) = self.g.trade.shipments.iter().find(|s| s.id == id) else {
            return;
        };
        let points: Vec<Point> = s.trip.stops.iter().map(|&a| self.spot(a)).collect();
        self.frame(&points)
    }
    /// Fit a route between the header controls and the inspector.
    pub fn frame(&mut self, points: &[Point]) {
        let (mut l, mut t) = points[0];
        let (mut r, mut b) = (l, t);
        for &(x, y) in points {
            l = l.min(x);
            r = r.max(x);
            t = t.min(y);
            b = b.max(y);
        }
        let compact = self.height < 445.;
        let pad = if self.width < 510. { 144. } else { 232. };
        self.scale = (((self.width - pad).max(64.) / (r - l).max(1.))
            .min((self.height - if compact { 168. } else { 340. }).max(38.) / (b - t).max(1.)))
        .clamp(self.min_scale(), 7.);
        self.center = ((l + r) * 0.5, (t + b) * 0.5 - 6. / self.scale);
    }
    pub fn manifest(&self, local: bool) -> String {
        let mut rows = String::new();
        let mut list = self
            .g
            .trade
            .shipments
            .iter()
            .filter(|s| {
                let (a, b) = s.deal.endpoints();
                s.visible(self.g.region) && (!local || [a, b].contains(&self.selected))
            })
            .collect::<Vec<_>>();
        list.sort_by_key(|s| s.end);
        for s in list {
            let (a, b) = s.deal.endpoints();
            write!(rows,"<button class='freight-row' data-action='track:{}'>{}<span><b>{} → {}</b><small>{} · {}</small><span class='track'><i style='width:{:.2}%'></i></span></span>{}</button>",s.id,vehicle(s.deal.good),self.w.places[a].city(),self.w.places[b].city(),load(s,false),duration(s.end-self.g.now),100.*s.progress(self.g.now),icon("right")).unwrap();
        }
        if !rows.is_empty() {
            rows.insert_str(0, "<h3>In transit</h3>")
        }
        rows
    }
    pub fn fleet_panel(&self) -> String {
        let g = &self.g;
        if let Some((id, gold)) = self.tracking
            && let Some(s) = g.trade.shipments.iter().find(|s| s.id == id)
        {
            let mut out = String::new();
            let (a, b) = ends(s, gold);
            let name = |i: usize| self.w.places[i].city();
            let area = |a: usize| self.w.areas[a].name.as_str();
            let (leg, _) = s.segment(g.now, gold);
            let stops = &s.trip.stops;
            let at_sea = self.w.ferry(stops[leg], stops[leg + 1]);
            let kind = if gold { 3 } else { s.deal.good };
            let progress = 100. * s.progress(g.now);
            let left = s.end - g.now;
            write!(out,"<div class='freight-card {}'><div class='vehicle-title'><div><small>{}</small><h2>{}</h2><b>{}</b></div>{}</div><div class='journey'><span><small>A · Departure</small><b>{}</b></span>{}<span><small>B · Arrival</small><b>{}</b></span></div><div class='track'><i style='width:{progress:.2}%'></i></div><div class='line'><span>{} km · {progress:.0}%</span><strong>{} left</strong></div></div>",if gold{"armored"}else{""},if g.speed==0 {"Paused"}else if at_sea {"At sea"}else{"On the road"},RIGS[kind],load(s,gold),vehicle(kind),name(a),icon("right"),name(b),s.trip.km,duration(left)).unwrap();
            write!(out,"<div class='datum'><span>{} to {}</span><b>{} of {}</b></div><div class='datum'><span>Arrival</span><b>{} · {}</b></div>",if at_sea{"Ferry"}else{"Road"},area(stops[leg+usize::from(!gold)]),if gold{stops.len()-1-leg}else{leg+1},stops.len()-1,date(s.end),time(s.end)).unwrap();
            if self.host() {
                out += "<div class='duo'>";
                out += &if g.speed == 0 {
                    button("play", "play", "Resume", "primary")
                } else {
                    button("play", "pause", "Pause", "primary")
                };
                out += &button(
                    &format!("arrive:{id}"),
                    "fast",
                    "Skip to arrival",
                    "secondary",
                );
                out += "</div>";
            }
            if !s.deal.domestic() {
                write!(out,"<h3>{}</h3><button class='freight-row' data-action='{}:{id}'>{}<span><b>{}</b><small>{} → {}</small></span>{}</button>",if gold{"Goods vehicle"}else{"Protected payment"},if gold{"track"}else{"guard"},vehicle(if gold{s.deal.good}else{3}), load(s,!gold),name(b),name(a),icon("right")).unwrap()
            }
            out += &button(
                &format!("{}:{id}", if gold { "guard" } else { "track" }),
                "focus",
                "Fit entire route",
                "secondary",
            );
            out += &button("deselect", "layers", "Local shipments", "secondary");
            return out;
        }
        let mut out = self.manifest(true);
        if out.is_empty() {
            write!(out,"<div class='empty-fleet'>{}<h2>No shipments in transit</h2><p>Dispatch a truck to track its journey. Foreign trades include an armored truck carrying payment back to the seller.</p></div>",vehicle(1)).unwrap()
        }
        out += &button(
            &format!("trade:{}", self.goods.unwrap_or(1)),
            "truck",
            "New shipment",
            "primary",
        );
        out += &self.routes(false, true);
        let mut receipts = g
            .log
            .iter()
            .filter(|e| {
                e.place == Some(self.selected)
                    && e.receipt.is_some_and(|pair| pair.contains(&g.region))
            })
            .take(5)
            .peekable();
        if receipts.peek().is_some() {
            out += "<h3>Recent deliveries</h3>";
            for event in receipts {
                if let Some(i) = event.place.filter(|&i| i < g.provinces.len()) {
                    write!(out,"<button class='policy' data-action='go:{i}'><div><b>{}</b><small>{} · {} · View city stock</small></div>{}</button>",event.message,date(event.at),time(event.at),icon("right")).unwrap();
                }
            }
        }
        out
    }

    fn trace(&self, lines: &mut String, s: &Shipment, selected: Option<bool>) {
        let stops = &s.trip.stops;
        let mut route = String::new();
        for (j, &i) in stops.iter().enumerate() {
            let (x, y) = self.spot(i);
            write!(route, "{}{} {}", if j == 0 { "M" } else { "L" }, x, y).unwrap()
        }
        let Some(gold) = selected else {
            write!(lines,r##"<path d="{route}" stroke="#091f34" stroke-width="3"/><path d="{route}" stroke="#acf9ff" stroke-width="1.8" stroke-dasharray="2 6"/>"##).unwrap();
            return;
        };
        let hue = if gold { "#ffd668" } else { "#68ffec" };
        let z = 1. / self.scale;
        write!(lines,r##"<path d="{route}" stroke="#09263d" stroke-width="7" stroke-opacity=".85"/><path class="tracked-path" d="{route}" stroke="{hue}" stroke-linecap="round" stroke-width="4" stroke-dasharray=".1 10"/>"##).unwrap();
        for leg in stops.windows(2) {
            let (x, y) = self.spot(leg[0]);
            let (a, b) = self.spot(leg[1]);
            if distance((x, y), (a, b)) > z * 56. {
                let angle = (b - y).atan2(a - x).to_degrees() + if gold { 180. } else { 0. };
                write!(lines,r##"<path d="M-5 -6L4 0L-5 6" transform="translate({} {}) rotate({angle}) scale({z})" fill="none" stroke="{hue}" stroke-width="3"/>"##,(x+a)/2.,(y+b)/2.).unwrap();
            }
        }
        let (a, b) = ends(s, gold);
        let above = self.at(a).1 <= self.at(b).1;
        for (i, key, up) in [(a, "A", above), (b, "B", !above)] {
            let (x, y) = self.at(i);
            let title = if key == "A" { "Departure" } else { "Arrival" };
            let label = if self.width < 510. && self.w.places[i].city().chars().count() > 10 {
                format!("{key} · {}", self.w.places[i].code)
            } else {
                format!("{key} · {}", self.w.places[i].city())
            };
            let half = label.chars().count() as i32 * 4 + 10;
            let dy = match (up, self.height < 445.) {
                (true, true) => -65,
                (true, false) => -80,
                (false, true) => 56,
                (false, false) => 68,
            };
            write!(lines,r##"<g class="endpoint" transform="translate({x} {y}) scale({z})"><title>{title}</title><path d="M0 0V{dy}" stroke="#0a1e2f" stroke-width="2"/><circle r="7" fill="{hue}" stroke="#0a1e2f" stroke-width="3"/><g transform="translate(0 {dy})"><rect x="-{half}" y="-13" width="{}" height="26" rx="8" fill="#081d32" stroke="{hue}"/><text y="4" fill="{hue}">{label}</text></g></g>"##,half*2).unwrap()
        }
    }
    pub fn freight_map(&self, lines: &mut String, units: &mut String) {
        let z = 1. / self.scale;
        let mut list = self
            .g
            .trade
            .shipments
            .iter()
            .filter(|s| s.visible(self.g.region))
            .collect::<Vec<_>>();
        list.sort_by_key(|s| self.tracking.is_some_and(|(id, _)| id == s.id));
        for s in list {
            let id = s.id;
            let selection = self.tracking.filter(|t| t.0 == id).map(|t| t.1);
            if selection.is_some() || self.tracking.is_none() {
                self.trace(lines, s, selection)
            }
            for gold in [selection != Some(true), selection == Some(true)] {
                if gold && s.deal.domestic() {
                    continue;
                }
                let (leg, t) = s.segment(self.g.now, gold);
                let from = s.trip.stops[leg];
                let to = s.trip.stops[leg + 1];
                let (x, y) = self.spot(from);
                let (a, b) = self.spot(to);
                let (dx, dy) = (a - x, b - y);
                let sign = if gold { -1. } else { 1. };
                let azimuth = (sign * dy / self.pitch()).atan2(sign * dx);
                let heading = (((sign * dy / 0.41).atan2(sign * dx) * 12. / std::f32::consts::TAU)
                    .round() as i32)
                    .rem_euclid(12);
                let kind = if self.w.ferry(from, to) {
                    4
                } else if gold {
                    3
                } else {
                    s.deal.good
                };
                let mut x = x + dx * t;
                let mut y = y + dy * t;
                let anchor = (x, y);
                if !s.deal.domestic() {
                    // Separate opposing sprites as they pass, keeping them close to the route elsewhere.
                    let (other, progress) = s.segment(self.g.now, !gold);
                    let (p, q) = self.spot(s.trip.stops[other]);
                    let (u, v) = self.spot(s.trip.stops[other + 1]);
                    let separation =
                        distance((x, y), (p + (u - p) * progress, q + (v - q) * progress)) / z;
                    let passing = (1. - (separation - 48.) / 64.).clamp(0., 1.);
                    let gap = if self.height < 445. {
                        15. + 25. * passing
                    } else {
                        20. + 33. * passing
                    };
                    let lane = sign * gap * z / distance((0., 0.), (dx, dy)).max(0.01);
                    x -= dy * lane;
                    y += dx * lane;
                }
                let active = selection == Some(gold);
                let scale = if active {
                    0.93
                } else if selection.is_some() {
                    0.69
                } else {
                    0.59
                };
                let scale = if self.height < 445. {
                    scale * 0.76
                } else {
                    scale
                };
                let hue = if gold { "#ffcf60" } else { "#62f3dc" };
                let action = if gold { "guard" } else { "track" };
                let value = load(s, gold);
                let (a, b) = ends(s, gold);
                let opacity = if self.tracking.is_some() && selection.is_none() {
                    0.53
                } else {
                    1.
                };
                let half = value.len() * 4 + 6;
                let marker = if selection.is_some() && !s.deal.domestic() {
                    let px = (anchor.0 - x) / z;
                    let py = (anchor.1 - y) / z;
                    format!(
                        r##"<g pointer-events="none"><path d="M0 0L{px} {py}" stroke="#0a1a2e" stroke-width="4"/><path d="M0 0L{px} {py}" stroke="{hue}" stroke-width="1.8"/><circle cx="{px}" cy="{py}" r="4" fill="{hue}" stroke="#102033" stroke-width="2"/></g>"##
                    )
                } else {
                    String::new()
                };
                write!(units,r##"<g class="town vehicle" data-action="{action}:{id}" data-vehicle="{action}-{id}" data-running="{}" transform="translate({x} {y})" opacity="{opacity}"><title>{value} · {} → {}</title><g transform="scale({z})">{marker}<ellipse cy="2" rx="{}" ry="{}" stroke="{hue}" stroke-width="{}" fill="#061927" fill-opacity=".72"/><use href="#rig{kind}-{heading}" class="model" data-azimuth="{azimuth}" transform="scale({scale})"/><rect x="-{half}" width="{}" y="12" height="17" rx="6" fill="#07192c" stroke="{hue}"/><text y="24" fill="{hue}">{value}</text></g></g>"##,self.g.speed>0,self.w.places[a].city(),self.w.places[b].city(),scale*48.,scale*17.,if active{2.5}else{1.},2*half).unwrap();
            }
        }
    }
}
