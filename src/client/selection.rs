use super::*;
use crate::{catalog::GOODS, network::RoadOrder};
use std::fmt::Write;

impl App {
    pub fn placement_order(&self, a: usize, id: &str) -> Result<RoadOrder, String> {
        if !self.g.controls_site(&self.w, a) {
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
        let attack = self.g.military_owner(&self.w, to) != self.g.region;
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
                if (cmd == "node" || cmd == "station" && self.node != Some(id))
                    && self.layer == 3
                    && count(self.force) > 0
                {
                    return self.march_now(id);
                }
                if cmd == "inspect-node" && !matches!(self.layer, 1 | 3) {
                    self.layer = 3;
                }
                self.pick(i, false);
                self.node = Some(id);
                if cmd == "station" && self.controls_source() {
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
        let (id, extra) = key.split_once(':').unwrap_or((key, ""));
        let Ok(id) = id.parse::<usize>() else {
            return String::new();
        };
        let node = matches!(kind, "node" | "confirm");
        let a = if node && self.w.junction(id) {
            id
        } else if kind == "pick" && id < self.w.places.len() {
            self.w.depot(id)
        } else {
            return String::new();
        };
        let mut s = String::new();
        if self.layer == 3 && count(self.force) > 0 && self.controls_source() {
            let own = self.g.military_owner(&self.w, a) == self.g.region;
            let away = self.node.unwrap_or_else(|| self.w.depot(self.selected)) != a;
            let cmd = format!("march-now:{a}");
            s += &wheel_action("move", &cmd, "Move", own && away);
            s += &wheel_action("attack", &cmd, "Attack", !own);
            if node {
                s += &wheel_action("inspect", &format!("inspect-node:{a}"), "Inspect", true);
            } else {
                s += &wheel_action("inspect", &format!("quick:inspect:{id}"), "City", true);
            }
            s += &wheel_action("clear", "deselect", "Deselect", true);
            write!(
                s,
                "<span><b>{}</b> · {} troops</span>",
                self.w.areas[a].name,
                count(self.force)
            )
            .unwrap();
        } else if node && self.g.controls_site(&self.w, a) {
            s = self.site_wheel(a, extra, kind == "confirm");
        }
        if !s.is_empty() {
            s += "<button class='cancel' data-close-wheel aria-label='Close orders'>x</button>";
        }
        s
    }
    fn site_wheel(&self, a: usize, extra: &str, confirm: bool) -> String {
        use crate::network::{Site, SiteAction};
        let sites = self.g.sites_at(&self.w, a);
        let index = if extra.is_empty() && !confirm {
            0
        } else {
            let Ok(which) = serde_json::from_str::<Site>(extra) else {
                return String::new();
            };
            let Some(k) = sites.iter().position(|v| *v == which) else {
                return String::new();
            };
            k
        };
        let Some(&site) = sites.get(index) else {
            return String::new();
        };
        let i = self.w.areas[a].province;
        let name = site.name();
        let key = serde_json::to_string(&site).unwrap();
        let order = |action| {
            format!(
                "act:{}",
                serde_json::to_string(&Command::Junction(RoadOrder::Manage {
                    area: a,
                    site,
                    action
                }))
                .unwrap()
            )
        };
        if confirm {
            return format!(
                "{}{}<span><b>Demolish {name}?</b><small>No refund · Junction #{a}</small></span>",
                wheel_action("move", &format!("radial:node:{a}:{key}"), "Keep", true),
                wheel_action(
                    "clear demolish",
                    &order(SiteAction::Demolish),
                    "Confirm",
                    true
                )
            );
        }
        let mut s = String::new();
        let mut details = String::new();
        let mut title = name.to_owned();
        let mut removable = true;
        match site {
            Site::Plot(slot, b) => {
                let cmd = format!("site-details:{a}:{slot}");
                title = format!("{name} · Lv {}", b.level);
                let mut offer = |class: &str, action, task, label: &str| {
                    let err = self.g.plan(i, task).err();
                    s += &wheel_action(class, &order(action), label, err.is_none());
                    let quote = err.unwrap_or_else(|| self.quote_label(i, task));
                    write!(details, "<small>{label} · {quote}</small>").unwrap()
                };
                if let Some(u) = b.kind.unit() {
                    offer(
                        "move",
                        SiteAction::Train,
                        Task::Train(slot),
                        &format!("Train {}", UNITS[u]),
                    );
                }
                offer(
                    "attack",
                    SiteAction::Upgrade,
                    Task::Improve(slot),
                    "Upgrade",
                );
                s += &wheel_action("inspect", &cmd, "Details", true);
                removable = !self.g.camps[i]
                    .queue
                    .iter()
                    .any(|j| j.task.site() == Some(slot));
            }
            _ => {
                let (cmd, label) = match site {
                    Site::Market => (format!("quick:market:{i}"), "Market"),
                    Site::Fountains => (format!("quick:happiness:{i}"), "Services"),
                    Site::Warehouse => (format!("node:{a}"), "Storage"),
                    _ => (format!("node:{a}"), "Defenses"),
                };
                s += &wheel_action("move", &cmd, label, true);
                if count(self.g.at_node(&self.w, a)) > 0 {
                    s += &wheel_action("inspect", &format!("station:{a}"), "Troops", true);
                }
            }
        }
        s += &wheel_action(
            "clear demolish",
            &format!("radial:confirm:{a}:{key}"),
            "Demolish",
            removable,
        );
        write!(
            s,
            "<span class='site-summary'><b>{title} · #{a}</b>{details}"
        )
        .unwrap();
        if sites.len() > 1 {
            let next = sites[(index + 1) % sites.len()];
            write!(s,"<button class='next-site' data-action='radial:node:{a}:{}'>Next · {} ({}/{})</button>",serde_json::to_string(&next).unwrap(),next.name(),index+1,sites.len()).unwrap();
        }
        s += "</span>";
        s
    }
}
fn wheel_action(class: &str, cmd: &str, label: &str, enabled: bool) -> String {
    format!(
        "<button class='{class}' data-action='{cmd}' {}>{label}</button>",
        if enabled { "" } else { "disabled" }
    )
}
