use super::*;
use crate::{catalog::GOODS, network::RoadOrder};
use std::fmt::Write;

impl App {
    pub fn placement_order(&self, a: usize, id: &str) -> Result<RoadOrder, String> {
        if !self.w.junction(a) || !self.g.owns(self.w.areas[a].province) {
            return Err("Choose an intersection you control".into());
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
                (0..PLOTS).find(|&j| c.empty(j)).ok_or("No free plots")?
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
        if !matches!(self.layer, 1..=3) || !self.g.owns(self.selected) {
            return;
        }
        let (model, name) = match id {
            "market_hall" => ("bank", "Market hall"),
            "fountains" => ("fountain", "Public fountains"),
            "warehouse" => ("warehouse", "Warehouse"),
            "barricade" => ("barricade", "Barricade"),
            "trap" => ("trap", "Trap"),
            _ => {
                let Some(k) = crate::catalog::BUILDINGS.iter().position(|v| *v == id) else {
                    return;
                };
                (KINDS[k].model(), KINDS[k].name())
            }
        };
        if !(0..self.w.areas.len()).any(|a| self.placement_order(a, id).is_ok()) {
            return notice("No eligible intersection. Check materials, research and free plots.");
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
                if let RoadOrder::Civic { kind, .. } = &order {
                    self.layer = if *kind == Project::Water { 2 } else { 1 };
                    self.economy_tab = 2;
                } else if let RoadOrder::Place { plot, .. } = &order {
                    self.layer = 3;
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
    pub fn available_units(&self) -> Army {
        self.node.map_or(self.g.camps[self.selected].army, |a| {
            self.g.at_node(&self.w, a)
        })
    }
    pub fn send_mission(&self, to: usize, kind: Mission) {
        let seat = self.w.places[to].seat;
        let from = (0..self.g.provinces.len())
            .filter(|&i| self.g.owns(i))
            .min_by_key(|&i| distance(self.w.places[i].seat, seat) as i64);
        if let Some(from) = from {
            send(Command::Send {
                from,
                to,
                kind,
                men: 0,
            })
        } else {
            notice("You need a city to send a mission")
        }
    }
    pub fn march_now(&self, to: usize) {
        let from = self.node.unwrap_or_else(|| self.w.depot(self.selected));
        if from == to || count(self.force) == 0 {
            return;
        }
        let p = self.w.areas[to].province;
        let attack = !self.g.owns(p);
        if self.w.junction(from) || self.w.junction(to) {
            send(Command::Junction(RoadOrder::March {
                from,
                to,
                army: self.force,
                attack,
            }))
        } else {
            send(Command::March {
                from: self.selected,
                to: p,
                kind: if attack {
                    Mission::Attack
                } else {
                    Mission::Transfer
                },
                army: self.force,
                trespass: false,
            })
        }
    }
    pub fn select_action(&mut self, cmd: &str, data: &str, id: usize) {
        match cmd {
            "station" | "node" | "inspect-node" if self.w.junction(id) => {
                let i = self.w.areas[id].province;
                if cmd == "node" && self.layer == 3 && count(self.force) > 0 {
                    return self.march_now(id);
                }
                if cmd == "inspect-node" && !matches!(self.layer, 1 | 3) {
                    self.layer = 3;
                }
                self.pick(i, false);
                self.node = Some(id);
                if cmd == "station" && self.g.owns(i) {
                    self.layer = 3;
                    self.choose_force(self.available_units())
                }
            }
            "march-now" if id < self.w.areas.len() => return self.march_now(id),
            "marketplace" => {
                self.mode(1);
                self.economy_tab = 3;
                let i = if self.show && self.g.owns(self.selected) {
                    self.selected
                } else {
                    self.g.home(&self.w)
                };
                self.pick(i, false)
            }
            "pool" => {
                self.market_good = id.min(GOODS.len() - 1);
                return self.panel();
            }
            "choose" => {
                if let Some((u, n)) = data.split_once(':')
                    && let (Ok(u), Ok(n)) = (u.parse::<usize>(), n.parse::<u32>())
                    && u < 3
                {
                    self.force[u] = n.min(self.available_units()[u]);
                    if count(self.force) == 0 {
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
                        self.layer = 3;
                        self.tab = 0
                    }
                    "workers" => {
                        self.layer = 3;
                        self.tab = 2
                    }
                    "troops" => {
                        self.layer = 3;
                        self.tab = 3;
                        self.choose_force(self.g.camps[i].army)
                    }
                    "market" => {
                        self.layer = 1;
                        self.economy_tab = 3
                    }
                    "budget" => {
                        self.layer = 1;
                        self.economy_tab = 2
                    }
                    "stock" => {
                        self.layer = 1;
                        self.economy_tab = 0
                    }
                    "fleet" => {
                        self.layer = 1;
                        self.economy_tab = 1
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
    pub fn unit_card(&self) -> String {
        let army = self.available_units();
        let name = self.node.map_or_else(
            || self.w.places[self.selected].city().to_string(),
            |a| self.w.areas[a].name.clone(),
        );
        let mut s = format!(
            "<div class='oprow'><b>{name}</b><strong id='chosen'>{} selected</strong><button data-action='deselect' aria-label='Deselect'>×</button></div>",
            count(self.force)
        );
        for (u, n) in army.into_iter().enumerate().filter(|(_, n)| *n > 0) {
            let v = self.force[u];
            write!(s,"<div class='unit-step'>{}<label for='amount{u}'>{}<small>Lv {} · {n} ready</small></label><button aria-label='Remove {}' data-action='choose:{u}:{}'>−</button><input id='amount{u}' data-live='amount{u}' value='{v}' type='number' min='0' max='{n}'><button aria-label='Add {}' data-action='choose:{u}:{}'>+</button></div>",barracks::model(MODELS[u]),UNITS[u],self.g.levels[self.g.region][u],UNITS[u],v.saturating_sub(1),UNITS[u],v+1).unwrap()
        }
        s + "<div class='oprow'><small>Hold a destination for orders</small><button data-action='portion:50'>Half</button><button data-action='portion:100'>All</button></div>"
    }
    pub fn radial_menu(&self, data: &str) -> String {
        let (kind, key) = data.split_once(':').unwrap_or(("pick", data));
        let Ok(id) = key.parse::<usize>() else {
            return String::new();
        };
        let node = kind == "node";
        let (i, a) = if node && self.w.junction(id) {
            (self.w.areas[id].province, id)
        } else if !node && id < self.w.places.len() {
            (id, self.w.depot(id))
        } else {
            return String::new();
        };
        let own = self.g.owns(i);
        let armed = count(self.force) > 0 && self.layer == 3;
        let inspect = if node {
            format!("node:{a}")
        } else {
            format!("pick:{i}")
        };
        let mut s = String::new();
        let mut option = |class: &str, cmd: &str, label: &str, enabled: bool| {
            write!(
                s,
                "<button class='{class}' data-action='{cmd}' {}>{label}</button>",
                if enabled { "" } else { "disabled" }
            )
            .unwrap()
        };
        if armed {
            let away = self.node.unwrap_or_else(|| self.w.depot(self.selected)) != a;
            option("move", &format!("march-now:{a}"), "Move", own && away);
            option("attack", &format!("march-now:{a}"), "Attack", !own);
            option("inspect", &format!("quick:inspect:{i}"), "City", true);
            option("clear", "deselect", "Deselect", true);
        } else if node {
            option(
                "move",
                &inspect,
                if self.g.network.nodes.get(&a).is_some_and(|n| n.warehouse) {
                    "Storage"
                } else {
                    "Build"
                },
                own,
            );
            option(
                "attack",
                &format!("station:{a}"),
                "Troops",
                own && count(self.g.at_node(&self.w, a)) > 0,
            );
            option("inspect", &inspect, "Inspect", true);
            option("clear", &format!("pick:{i}"), "City", true)
        } else {
            let choices = match (self.layer, own) {
                (0, false) => [
                    ("talk", "Mission"),
                    ("ad", "Propaganda"),
                    ("aid", "Aid"),
                    ("spy", "Spy"),
                ],
                (1, true) => [
                    ("market", "Market"),
                    ("stock", "Goods"),
                    ("budget", "Budget"),
                    ("fleet", "Fleet"),
                ],
                (2, true) => [
                    ("relief", "Relief"),
                    ("water", "Water"),
                    ("happiness", "Details"),
                    ("budget", "Budget"),
                ],
                (3, true) => [
                    ("build", "Build"),
                    ("train", "Train"),
                    ("troops", "Troops"),
                    ("workers", "Workers"),
                ],
                (_, true) => [
                    ("coalitions", "Coalitions"),
                    ("market", "Market"),
                    ("build", "Build"),
                    ("happiness", "Services"),
                ],
                _ => [
                    ("inspect", "Inspect"),
                    ("relations", "Relations"),
                    ("aid", "Aid"),
                    ("talk", "Mission"),
                ],
            };
            for (pos, (key, label)) in ["move", "attack", "inspect", "clear"]
                .into_iter()
                .zip(choices)
            {
                option(pos, &format!("quick:{key}:{i}"), label, true)
            }
        }
        write!(s,"<button class='cancel' data-close-wheel aria-label='Close orders'>×</button><span><b>{}</b> {}</span>",self.w.areas[a].name,if armed{format!("· {} troops",count(self.force))}else{String::new()}).unwrap();
        s
    }
}
