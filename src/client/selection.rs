use super::*;
use crate::{catalog::GOODS, network::RoadOrder};
use std::fmt::Write;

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
        if !matches!(self.layer, 1..=3) || !self.g.owns(self.selected) {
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
                if cmd == "inspect-node" && !matches!(self.layer, 1 | 3) {
                    self.layer = 3;
                }
                self.pick(i, false);
                self.node = Some(id);
                if cmd == "station" && self.controls_source() {
                    self.layer = 3;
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
                    && u < 3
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
        if let Some(source) = self.source() {
            let plan = self.plan_from(source, a);
            let attack = plan.as_ref().is_some_and(|p| p.attack);
            let cmd = format!("march-now:{a}");
            s += &wheel_action(
                "move",
                &cmd,
                t!("selection.move"),
                plan.is_some() && !attack,
            );
            s += &wheel_action("attack", &cmd, t!("word.attack"), attack);
            if node {
                s += &wheel_action(
                    "inspect",
                    &format!("inspect-node:{a}"),
                    t!("selection.inspect"),
                    true,
                );
            } else {
                s += &wheel_action(
                    "inspect",
                    &format!("quick:inspect:{id}"),
                    t!("selection.city"),
                    true,
                );
            }
            s += &wheel_action("clear", "deselect", t!("selection.deselect"), true);
            write!(s, "<span><b>{}</b></span>", self.place(a)).unwrap();
        } else if node && self.g.controls_site(&self.w, a) {
            s = self.site_wheel(a, extra, kind == "confirm");
        }
        if !s.is_empty() {
            s += &format!(
                "<button class='cancel' data-close-wheel aria-label='{}'>x</button>",
                t!("selection.close_orders")
            );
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
                "{}{}<span><b>{}</b><small>{} · {}</small></span>",
                wheel_action(
                    "move",
                    &format!("radial:node:{a}:{key}"),
                    t!("barracks.keep"),
                    true
                ),
                wheel_action(
                    "clear demolish",
                    &order(SiteAction::Demolish),
                    t!("selection.confirm"),
                    true
                ),
                t!("selection.demolish", name),
                t!("selection.no_refund"),
                t!("selection.junction", a)
            );
        }
        let mut s = String::new();
        let mut details = String::new();
        let mut title = name.to_owned();
        let mut removable = true;
        match site {
            Site::Plot(slot, b) => {
                let cmd = format!("site-details:{a}:{slot}");
                title = format!("{name} · {}", t!("camp.grade", b.level));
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
                        &t!("camp.train", unit(u)),
                    );
                }
                if let Some(u) = b.kind.specialist()
                    && self.trains(self.g.region, u)
                {
                    offer(
                        "special",
                        SiteAction::Special,
                        Task::Special(slot),
                        &t!("camp.train", unit(u)),
                    );
                }
                offer(
                    "attack",
                    SiteAction::Upgrade,
                    Task::Improve(slot),
                    t!("barracks.upgrade"),
                );
                s += &wheel_action("inspect", &cmd, t!("selection.details"), true);
                removable = !self.g.camps[i]
                    .queue
                    .iter()
                    .any(|j| j.task.site() == Some(slot));
            }
            _ => {
                let (cmd, label) = match site {
                    Site::Market => (format!("quick:market:{i}"), t!("selection.market")),
                    Site::Fountains => (format!("quick:happiness:{i}"), t!("selection.services")),
                    _ => (format!("node:{a}"), t!("selection.defenses")),
                };
                s += &wheel_action("move", &cmd, label, true);
                if count(self.g.at_node(&self.w, a)) > 0 {
                    s += &wheel_action("inspect", &format!("station:{a}"), t!("word.troops"), true);
                }
            }
        }
        s += &wheel_action(
            "clear demolish",
            &format!("radial:confirm:{a}:{key}"),
            t!("barracks.demolish"),
            removable,
        );
        write!(
            s,
            "<span class='site-summary'><b>{title} · #{a}</b>{details}"
        )
        .unwrap();
        if sites.len() > 1 {
            let next = sites[(index + 1) % sites.len()];
            write!(s, "<button class='next-site' data-action='radial:node:{a}:{}'>{} · {} ({}/{})</button>", serde_json::to_string(&next).unwrap(), t!("selection.next"), next.name(), index+1, sites.len()).unwrap();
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
