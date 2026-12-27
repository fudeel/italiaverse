use super::*;
use crate::{catalog::GOODS, network::RoadOrder};

impl App {
    pub fn placement_order(&self, a: usize, id: &str) -> Result<RoadOrder, String> {
        if !self.g.controls_site(&self.w, a) {
            return Err(t!("selection.choose_intersection_you_control").into());
        }
        let i = self.w.areas[a].province;
        if matches!(id, "market_hall" | "fountains") {
            let kind = if id == "market_hall" {
                Project::Market
            } else {
                Project::Water
            };
            self.g.project_check(i, kind)?;
            return Ok(RoadOrder::Civic { area: a, kind });
        }
        if let Some(k) = crate::catalog::BUILDINGS.iter().position(|v| *v == id) {
            let c = &self.g.camps[i];
            let plot = if i == self.selected && c.empty(self.plot) {
                self.plot
            } else {
                (0..PLOTS)
                    .find(|&j| c.empty(j))
                    .ok_or(t!("selection.no_free_plots"))?
            };
            self.g.plan(i, Task::Build(plot, KINDS[k]))?;
            Ok(RoadOrder::Place {
                area: a,
                plot,
                kind: KINDS[k],
            })
        } else {
            self.g.node_plan(&self.w, a, id)?;
            Ok(RoadOrder::Build(a, id.into()))
        }
    }
    pub fn begin_placement(&mut self, id: &str) {
        if !matches!(self.layer, 1..=3 | TROOPS) || !self.g.owns(self.selected) {
            return;
        }
        let (model, name) = match id {
            "market_hall" => ("bank", t!("site.market_hall")),
            "fountains" => ("fountain", t!("site.public_fountains")),
            "barricade" => ("barricade", t!("site.barricade")),
            "trap" => ("trap", t!("site.trap")),
            _ => {
                let Some(k) = crate::catalog::BUILDINGS.iter().position(|v| *v == id) else {
                    return;
                };
                (KINDS[k].model(), KINDS[k].name())
            }
        };
        if !(0..self.w.areas.len()).any(|a| self.placement_order(a, id).is_ok()) {
            return notice(t!("selection.no_eligible_intersection_check"));
        }
        self.reset_selection();
        self.placing = Some(id.into());
        self.show = false;
        html("ghost-model", &barracks::model(model));
        html("place-title", name);
        self.redraw();
    }
    pub fn cancel_placement(&mut self) {
        if self.placing.take().is_some() {
            self.show = true;
            self.redraw()
        }
    }
    pub fn commit_placement(&mut self, a: usize) {
        let Some(id) = &self.placing else { return };
        match self.placement_order(a, id) {
            Err(why) => notice(&why),
            Ok(order) => {
                let i = self.w.areas[a].province;
                self.pick(i, false);
                if matches!(order, RoadOrder::Civic { .. }) {
                    self.layer = 2;
                } else if let RoadOrder::Place { plot, .. } = &order {
                    self.settle_layer();
                    self.tab = 1;
                    self.plot = *plot;
                } else {
                    self.node = Some(a);
                }
                self.redraw();
                send(Command::Junction(order))
            }
        }
    }

    pub fn deselect(&mut self) {
        self.tracking = None;
        self.show = false;
        self.node = None;
        self.reset_selection();
    }
    pub fn controls_source(&self) -> bool {
        self.node.map_or_else(
            || self.g.owns(self.selected),
            |a| self.g.military_owner(&self.w, a) == self.g.region,
        )
    }
    pub fn available_units(&self) -> Army {
        self.node.map_or(self.g.camps[self.selected].army, |a| {
            self.g.at_node(&self.w, a)
        })
    }
    pub fn send_mission(&mut self, to: usize, kind: Mission) {
        let seat = self.w.places[to].seat;
        let from = (0..self.g.provinces.len())
            .filter(|&i| self.g.owns(i))
            .min_by_key(|&i| distance(self.w.places[i].seat, seat) as i64);
        if let Some(from) = from {
            self.agree(Command::Send {
                from,
                to,
                kind,
                men: 0,
            })
        } else {
            notice(t!("selection.you_need_city_send"))
        }
    }
    pub fn select_action(&mut self, cmd: &str, data: &str, id: usize) {
        match cmd {
            "station" | "node" | "inspect-node" if self.w.junction(id) => {
                let i = self.w.areas[id].province;
                if cmd == "node" && self.source().is_some() {
                    return self.command(id);
                }
                let target = self.target;
                if cmd == "inspect-node" && !matches!(self.layer, 1 | 3 | TROOPS) {
                    self.layer = 3;
                }
                self.pick(i, false);
                self.node = Some(id);
                if cmd == "station" && self.controls_source() {
                    self.layer = TROOPS;
                    self.choose_force(self.available_units());
                    self.target = target
                }
            }
            "march-now" if id < self.w.areas.len() => return self.command(id),
            "marketplace" => {
                self.mode(1);
                self.open_trade();
                let i = if self.show && self.g.owns(self.selected) {
                    self.selected
                } else {
                    self.g.home(&self.w)
                };
                self.pick(i, false)
            }
            "pool" => {
                self.economy_tab = 1;
                self.market_good = id.min(GOODS - 1);
                self.trade_side = super::warehouse::BUY;
                return self.panel();
            }
            "choose" => {
                if let Some((u, n)) = data.split_once(':')
                    && let (Ok(u), Ok(n)) = (u.parse::<usize>(), n.parse::<u32>())
                    && u < self.force.len()
                {
                    self.force[u] = n.min(self.available_units()[u]);
                    if count(self.force) == 0 && self.target.is_none() {
                        self.deselect()
                    }
                }
            }
            "quick" => {
                let Some((key, target)) = data.split_once(':') else {
                    return;
                };
                let Ok(i) = target.parse::<usize>() else {
                    return;
                };
                if i >= self.w.places.len() {
                    return;
                }
                if matches!(key, "aid" | "talk" | "ad") {
                    return self.send_mission(
                        i,
                        match key {
                            "aid" => Mission::Aid,
                            "talk" => Mission::Diplomacy,
                            _ => Mission::Propaganda,
                        },
                    );
                }
                self.pick(i, false);
                match key {
                    "build" => {
                        self.layer = 3;
                        self.tab = 1
                    }
                    "train" => {
                        self.layer = TROOPS;
                        self.tab = 3
                    }
                    "workers" => {
                        self.layer = 3;
                        self.tab = 2
                    }
                    "troops" => {
                        self.layer = TROOPS;
                        self.tab = 3;
                        self.choose_force(self.g.camps[i].army)
                    }
                    "budget" => self.layer = 2,
                    "stock" | "market" => {
                        self.layer = 1;
                        self.economy_tab = usize::from(key == "market")
                    }
                    "happiness" => self.layer = 2,
                    "spy" => self.open("espionage"),
                    "relations" => {
                        self.peer = self.g.provinces[i].owner;
                        self.open("relations")
                    }
                    "coalitions" => self.open("coalitions"),
                    "relief" => return send(Command::Civic(i, Project::Relief)),
                    "water" => {
                        self.layer = 2;
                        return self.begin_placement("fountains");
                    }
                    _ => {}
                }
            }
            _ => return,
        }
        self.redraw()
    }
}
