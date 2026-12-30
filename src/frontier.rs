//! Where the borders of the regions run on the map. A province changes hands when its seat
//! falls, but its border does not jump: while troops occupy a province, their border moves
//! through it comune by comune, and it reaches the far side when the seat falls. A province that
//! changes hands without a siege is crossed in the same way, in a few steps. This is a picture of
//! the siege and no rule reads it.
use crate::{
    comuni::Comune,
    game::Game,
    geo::{Point, World, distance},
};
use std::collections::BTreeMap;

/// Steps in which a border crosses a whole province when nothing else sets the pace.
const STEPS: usize = 14;

/// The order in which a province falls to one government. Each comune has the moment it falls,
/// counted in occupied areas: 1.5 lies halfway through the second area of the siege.
struct Sweep {
    path: Vec<usize>,
    order: Vec<(f32, usize)>,
}
/// The borders as the map shows them now.
#[derive(Default)]
pub struct Frontier {
    /// The government shown in each comune. Empty until the comuni load.
    held: Vec<usize>,
    /// Provinces on the move, by province and advancing government.
    sweeps: BTreeMap<(usize, usize), Sweep>,
    /// The comune along each segment of a province border, by arc and province.
    edges: BTreeMap<(usize, usize), Vec<usize>>,
}
/// A border line and whether it bounds the land of the player.
pub struct Line {
    pub points: Vec<Point>,
    pub own: bool,
}

/// How far a siege has come, in occupied areas.
fn reach(s: &crate::siege::Siege, now: i64) -> f32 {
    s.taken as f32 + if s.fighting { 0. } else { s.progress(now) }
}
fn off_segment(p: Point, a: Point, b: Point) -> f32 {
    let (u, v) = (b.0 - a.0, b.1 - a.1);
    let t = ((p.0 - a.0) * u + (p.1 - a.1) * v) / (u * u + v * v).max(1e-9);
    let t = t.clamp(0., 1.);
    distance(p, (a.0 + u * t, a.1 + v * t))
}
/// Join lines that end where another begins.
fn chain(mut lines: Vec<Vec<Point>>) -> Vec<Vec<Point>> {
    let mut out = vec![];
    while let Some(mut line) = lines.pop() {
        for _ in 0..2 {
            while let Some(k) = lines.iter().position(|l| {
                let end = line[line.len() - 1];
                l[0] == end || l[l.len() - 1] == end
            }) {
                let mut next = lines.swap_remove(k);
                if next[0] != line[line.len() - 1] {
                    next.reverse()
                }
                line.extend_from_slice(&next[1..])
            }
            line.reverse()
        }
        out.push(line)
    }
    out
}

impl World {
    /// The comuni of a province in the order they fall to troops that come from `from` and
    /// occupy the areas of `path`. The land they hold never falls apart, except on islands.
    fn sweep(&self, province: usize, path: &[usize], from: Point) -> Vec<(f32, usize)> {
        let center = |k: usize| self.areas[path[k]].center;
        let members: Vec<usize> = (0..self.comuni.len())
            .filter(|&j| self.comuni[j].province == province)
            .collect();
        // Every area falls together with the nearest one on the road to the seat.
        let stage = |c: &Comune| {
            path.iter().position(|&a| a == c.area).unwrap_or_else(|| {
                let p = self.areas[c.area].center;
                (0..path.len())
                    .min_by(|&a, &b| distance(center(a), p).total_cmp(&distance(center(b), p)))
                    .unwrap()
            })
        };
        let start = {
            let (a, d) = (center(0), distance(center(0), from).max(0.01));
            let f = (14. / d).min(1.);
            (a.0 + (from.0 - a.0) * f, a.1 + (from.1 - a.1) * f)
        };
        let key: BTreeMap<usize, (usize, f32)> = members
            .iter()
            .map(|&j| {
                let c = &self.comuni[j];
                let k = stage(c);
                let origin = if k == 0 { start } else { center(k - 1) };
                (j, (k, distance(c.label, origin)))
            })
            .collect();
        let first = |list: &mut dyn Iterator<Item = usize>| {
            list.min_by(|a, b| key[a].0.cmp(&key[b].0).then(key[a].1.total_cmp(&key[b].1)))
        };
        let mut near: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for arc in &self.comune_arcs {
            if let [a, b] = arc.sides[..]
                && key.contains_key(&a)
                && key.contains_key(&b)
            {
                near.entry(a).or_default().push(b);
                near.entry(b).or_default().push(a)
            }
        }
        // Take the next comune beside the land already held.
        let (mut taken, mut edge): (Vec<usize>, Vec<usize>) = (vec![], vec![]);
        let mut open = members.clone();
        while !open.is_empty() {
            // Land that is nearly surrounded goes first, so the front stays in one piece.
            let ring = |j: &usize| {
                let beside = &near[j];
                4 * beside.iter().filter(|k| !open.contains(k)).count() >= 3 * beside.len()
            };
            let next = first(&mut edge.iter().copied().filter(ring))
                .or_else(|| first(&mut edge.iter().copied()))
                .or_else(|| first(&mut open.iter().copied()))
                .unwrap();
            open.retain(|&j| j != next);
            edge.retain(|&j| j != next);
            for &j in near.get(&next).into_iter().flatten() {
                if open.contains(&j) && !edge.contains(&j) {
                    edge.push(j)
                }
            }
            taken.push(next)
        }
        let mut whole = vec![0f32; path.len()];
        for &j in &taken {
            whole[key[&j].0] += self.comuni[j].size
        }
        let mut part = vec![0f32; path.len()];
        let mut last = 0f32;
        taken
            .into_iter()
            .map(|j| {
                let k = key[&j].0;
                part[k] += self.comuni[j].size;
                last = last.max(k as f32 + (part[k] / whole[k].max(1e-6)).min(1.));
                (last, j)
            })
            .collect()
    }
    /// The comune on one side of every segment of a province border. Both kinds of borders come
    /// from the same survey but were simplified apart, so the nearest comune border decides.
    fn alongside(&self, arc: usize, province: usize) -> Vec<usize> {
        let mine = |j: &&usize| self.comuni[**j].province == province;
        let rim: Vec<(usize, &[Point])> = self
            .comune_arcs
            .iter()
            .filter(|a| a.sides.iter().filter(mine).count() == 1)
            .map(|a| (*a.sides.iter().find(mine).unwrap(), &a.points[..]))
            .collect();
        self.arcs[arc]
            .points
            .windows(2)
            .map(|s| {
                let p = ((s[0].0 + s[1].0) * 0.5, (s[0].1 + s[1].1) * 0.5);
                let mut best = (f32::MAX, 0);
                for &(j, line) in &rim {
                    for q in line.windows(2) {
                        let d = off_segment(p, q[0], q[1]);
                        if d < best.0 {
                            best = (d, j)
                        }
                    }
                }
                best.1
            })
            .collect()
    }
}

impl Frontier {
    /// Whether the borders follow the comuni. Until those load they follow whole provinces.
    pub fn ready(&self) -> bool {
        !self.held.is_empty()
    }
    /// The government that holds each comune by the rules and the sieges.
    fn target(&self, w: &World, g: &Game) -> Vec<usize> {
        let mut held: Vec<usize> = w
            .comuni
            .iter()
            .map(|c| g.provinces[c.province].owner)
            .collect();
        // The first siege of a province holds what it took, whoever comes later.
        for s in g.sieges.iter().rev() {
            if let Some(sweep) = self.sweeps.get(&(s.province, s.region)) {
                let to = reach(s, g.now);
                for &(_, j) in sweep.order.iter().take_while(|&&(t, _)| t <= to) {
                    held[j] = s.region
                }
            }
        }
        held
    }
    /// Learn the road of every siege.
    fn plan(&mut self, w: &World, g: &Game) {
        for s in &g.sieges {
            let known = self.sweeps.get(&(s.province, s.region));
            if known.is_none_or(|k| k.path != s.path) {
                let order = w.sweep(s.province, &s.path, w.places[s.from].seat);
                let path = s.path.clone();
                self.sweeps
                    .insert((s.province, s.region), Sweep { path, order });
            }
        }
    }
    /// Show the borders where they are, for a map that was not on screen before.
    pub fn settle(&mut self, w: &World, g: &Game) {
        self.plan(w, g);
        self.held = self.target(w, g);
    }
    /// Whether some land still has to change hands on the map.
    pub fn moving(&mut self, w: &World, g: &Game) -> bool {
        if !self.ready() {
            return false;
        }
        self.plan(w, g);
        let target = self.target(w, g);
        let late: Vec<usize> = (0..target.len())
            .filter(|&j| self.held[j] != target[j])
            .map(|j| w.comuni[j].province)
            .collect();
        self.sweeps
            .retain(|&(p, r), _| late.contains(&p) || g.siege(p, r).is_some());
        !late.is_empty()
    }
    /// Move every border one step towards its place.
    pub fn advance(&mut self, w: &World, g: &Game) {
        let target = self.target(w, g);
        let mut late: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for (j, c) in w.comuni.iter().enumerate() {
            if self.held[j] != target[j] {
                late.entry(c.province).or_default().push(j)
            }
        }
        for (p, list) in late {
            let to = target[list[0]];
            let from = self.held[list[0]];
            // Land that was lost again is given up in the opposite order.
            let back = !self.sweeps.contains_key(&(p, to)) && self.sweeps.contains_key(&(p, from));
            if !back && !self.sweeps.contains_key(&(p, to)) {
                let seat = w.places[p].seat;
                let near = (0..w.places.len())
                    .filter(|&i| i != p && g.provinces[i].owner == to)
                    .map(|i| w.places[i].seat)
                    .min_by(|a, b| distance(*a, seat).total_cmp(&distance(*b, seat)));
                let path = vec![w.depot(p)];
                let order = w.sweep(p, &path, near.unwrap_or(seat));
                self.sweeps.insert((p, to), Sweep { path, order });
            }
            let sweep = &self.sweeps[&(p, if back { from } else { to })];
            let step = sweep.order.len().div_ceil(STEPS);
            let mut order: Vec<usize> = sweep.order.iter().map(|&(_, j)| j).collect();
            if back {
                order.reverse()
            }
            let next = order.into_iter().filter(|&j| self.held[j] != target[j]);
            for j in next.take(step).collect::<Vec<_>>() {
                self.held[j] = target[j]
            }
        }
    }
    /// The land shown under another government than the one that owns its province: comuni by
    /// province and government.
    pub fn gains(&self, w: &World, g: &Game) -> BTreeMap<(usize, usize), Vec<usize>> {
        let mut out: BTreeMap<_, Vec<usize>> = BTreeMap::new();
        for (j, (&r, c)) in self.held.iter().zip(&w.comuni).enumerate() {
            if g.provinces[c.province].owner != r {
                out.entry((c.province, r)).or_default().push(j)
            }
        }
        out
    }
    /// Every border between two governments. The open coast is not one.
    pub fn lines(&mut self, w: &World, player: usize) -> Vec<Line> {
        // Provinces that one government holds in full keep their simple outline.
        let mut whole: Vec<Option<Option<usize>>> = vec![None; w.places.len()];
        for (&r, c) in self.held.iter().zip(&w.comuni) {
            let p = &mut whole[c.province];
            *p = match *p {
                None => Some(Some(r)),
                Some(Some(q)) if q == r => *p,
                _ => Some(None),
            }
        }
        let mut lines = vec![];
        // Pieces of a border that runs through a province, by whether they bound the player.
        let mut runs = [vec![], vec![]];
        for (k, arc) in w.arcs.iter().enumerate() {
            let [a, b] = arc.sides[..] else { continue };
            if let (Some(Some(q)), Some(Some(r))) = (whole[a], whole[b]) {
                if q != r {
                    lines.push(Line {
                        points: arc.points.clone(),
                        own: q == player || r == player,
                    })
                }
                continue;
            }
            for p in [a, b] {
                if whole[p] == Some(None) && !self.edges.contains_key(&(k, p)) {
                    self.edges.insert((k, p), w.alongside(k, p));
                }
            }
            let side = |p: usize, n: usize| match whole[p] {
                Some(Some(r)) => r,
                _ => self.held[self.edges[&(k, p)][n]],
            };
            let mut open: Option<(bool, Vec<Point>)> = None;
            for (n, s) in arc.points.windows(2).enumerate() {
                let (q, r) = (side(a, n), side(b, n));
                let own = q == player || r == player;
                if q != r
                    && let Some((_, line)) = open.as_mut().filter(|o| o.0 == own)
                {
                    line.push(s[1]);
                    continue;
                }
                if let Some((own, line)) = open.take() {
                    runs[usize::from(own)].push(line)
                }
                if q != r {
                    open = Some((own, s.to_vec()))
                }
            }
            if let Some((own, line)) = open {
                runs[usize::from(own)].push(line)
            }
        }
        let mut inner = [vec![], vec![]];
        for arc in &w.comune_arcs {
            let [a, b] = arc.sides[..] else { continue };
            let (q, r) = (self.held[a], self.held[b]);
            if q != r && w.comuni[a].province == w.comuni[b].province {
                inner[usize::from(q == player || r == player)].push(arc.points.clone())
            }
        }
        for (own, (runs, inner)) in runs.into_iter().zip(inner).enumerate() {
            let ends: Vec<Point> = runs.iter().flat_map(|l| [l[0], l[l.len() - 1]]).collect();
            // The front meets the old border of the province where that one stops.
            let mut all = runs;
            for mut line in chain(inner) {
                if line[0] != line[line.len() - 1] {
                    for _ in 0..2 {
                        let end = line[line.len() - 1];
                        if let Some(&p) = ends
                            .iter()
                            .filter(|&&p| distance(p, end) < 4.)
                            .min_by(|a, b| distance(**a, end).total_cmp(&distance(**b, end)))
                            && p != end
                        {
                            line.push(p)
                        }
                        line.reverse()
                    }
                }
                all.push(line)
            }
            for points in chain(all) {
                lines.push(Line {
                    points,
                    own: own == 1,
                })
            }
        }
        lines
    }
}
