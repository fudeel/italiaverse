use super::*;
/// The Economy tab of the workers.
pub const LABOR: usize = 3;
pub const PEOPLE: [&str; 6] = ["farmer", "logger", "mason", "worker", "ship", "worker"];
impl App {
    pub fn reset_selection(&mut self) {
        self.placing = None;
        self.aim = None;
        self.target = None;
        self.column = None;
        self.steering = false;
        self.siege = None;
        self.building = None;
        self.group = None;
        self.tax_draft = None;
        self.qty = 0;
        self.force = Army::default()
    }
    pub fn redraw(&self) {
        self.header();
        self.tools();
        self.panel();
        self.land();
        self.labels();
        self.select_border();
        self.movement();
        self.atmosphere()
    }
    pub fn mode(&mut self, id: usize) {
        self.open("");
        self.reset_selection();
        self.layer = id;
        if self.tracking.take().is_some() {
            self.focus(self.selected);
        }
        self.view();
        self.tab = self.front();
        self.node = None;
        self.redraw()
    }
    /// The tab that a province opens with.
    pub fn front(&self) -> usize {
        if self.layer == TROOPS { 3 } else { 1 }
    }
    /// Buildings are managed in the Region view, those of the army also among the troops.
    pub fn settle_layer(&mut self) {
        if self.layer != TROOPS {
            self.layer = 3
        }
    }
    /// Choose troops at the current place. An order in review keeps its destination.
    pub fn choose_force(&mut self, a: Army) {
        let target = self.target;
        self.reset_selection();
        self.tab = 3;
        self.force = a;
        self.target = target.filter(|_| count(a) > 0);
    }
    pub fn group_select(&mut self, r: usize) -> bool {
        let n = self.g.camps[self.selected].group(r);
        if n == 0 {
            notice(t!("field.choose_group_has_workers"));
            return false;
        }
        if self.group != Some(r) {
            self.reset_selection();
            self.qty = n;
            self.group = Some(r)
        }
        self.economy_tab = LABOR;
        true
    }
    /// A click on a town: where selected troops or workers go, else the town to look at.
    pub fn destination(&mut self, i: usize) {
        if self.source().is_some() {
            return self.command(self.w.depot(i));
        }
        self.aim = None;
        if self.layer != 1 || self.selected == i || self.group.is_none() {
            self.pick(i, false);
            return;
        }
        if !self.g.owns(i) {
            notice(t!("field.workers_need_town_yours"));
            return;
        }
        send(Command::Workers {
            from: self.selected,
            to: i,
            source: self.group.unwrap(),
            role: IDLE,
            amount: self.qty,
        })
    }
    /// Attack or reach the town on the panel with the army of another town.
    pub fn send_from(&mut self, from: usize) {
        self.sortie(from, self.w.depot(self.selected))
    }
    /// Send the garrison of a town to a place.
    pub fn sortie(&mut self, from: usize, to: usize) {
        self.layer = TROOPS;
        self.pick(from, false);
        self.choose_force(self.g.camps[from].army);
        self.command(to);
        self.redraw()
    }
    pub fn interact(&mut self, key: &str, i: usize, _x: f32, _y: f32) {
        // Workers are sent around in the Economy view, soldiers in the Troops view.
        let view = match key {
            "clear" => self.layer,
            "hands" | "group" | "more" | "fewer" | "whole" => 1,
            _ => TROOPS,
        };
        if self.layer != view {
            return;
        }
        if key == "soldiers" || key == "hands" {
            let army = self.g.troops_of(&self.w, self.w.depot(i), self.g.region);
            if !self.g.owns(i) && (key == "hands" || count(army) == 0) {
                return;
            }
            if key == "soldiers" {
                // A click on another army while reviewing an order sends that army instead.
                let target = self.target;
                if self.selected != i || self.node.is_some() || count(self.force) == 0 {
                    self.pick(i, false);
                    self.choose_force(army);
                    self.target = target
                }
            } else {
                self.pick(i, false);
                self.economy_tab = LABOR;
                if self.g.camps[i].idle() > 0 {
                    self.group_select(IDLE);
                }
            }
        } else {
            let id = self.selected;
            let troops = matches!(key, "clear" | "unit" | "portion") && self.controls_source();
            if !self.g.owns(id) && !troops {
                return;
            }
            let c = &self.g.camps[id];
            let army = self.available_units();
            match key {
                "clear" => self.reset_selection(),
                "regroup" => return send(Command::Deploy(id, None)),
                "unit" => {
                    let mut a = self.force;
                    a[i] = if a[i] > 0 { 0 } else { army[i] };
                    self.choose_force(a)
                }
                "portion" => self.choose_force(resize(
                    army,
                    (count(army) as u64 * i as u64).div_ceil(100) as u32,
                )),

                "group" => {
                    if self.group == Some(i) {
                        self.reset_selection()
                    } else {
                        self.group_select(i);
                    }
                }
                "more" | "fewer" | "whole" => {
                    if let Some(r) = self.group {
                        let max = c.group(r);
                        self.qty = match key {
                            "more" => (self.qty + 1).min(max),
                            "whole" => max,
                            _ => self.qty.saturating_sub(1).max(1),
                        }
                    }
                }
                _ => return,
            }
        }
        self.redraw()
    }
    /// Troops or workers dragged onto the map take the order at the drop.
    pub fn drop_order(&mut self, data: &str, x: f32, y: f32) {
        self.aim = None;
        if !matches!(self.layer, 1 | TROOPS) {
            return;
        }
        let Some((origin, target)) = data.split_once('|') else {
            return;
        };
        let parts = |s: &str| {
            s.split_once(':')
                .and_then(|(_, n)| n.parse::<usize>().ok())
                .unwrap_or_default()
        };
        let n = parts(origin);
        let j = parts(target);
        match origin.split(':').next().unwrap() {
            "station" => {
                if self.node != Some(n) || count(self.force) == 0 {
                    self.deselect();
                    self.select_action("station", "", n);
                }
            }
            "column" => {
                if self.column != Some(n as u32) {
                    self.select_column(n as u32)
                }
                // Whoever drags a column wants it there now.
                self.steering = true
            }
            key => self.interact(key, n, x, y),
        }
        if target.starts_with("node:") {
            self.command(j)
        } else if target.starts_with("pick:") {
            self.destination(j)
        }
    }
}
