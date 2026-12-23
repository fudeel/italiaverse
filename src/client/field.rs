use super::*;
pub const PEOPLE: [&str; 6] = ["farmer", "logger", "mason", "worker", "ship", "worker"];
impl App {
    pub fn reset_selection(&mut self) {
        self.placing = None;
        self.aim = None;
        self.group = None;
        self.tax_draft = None;
        self.qty = 0;
        self.force = [0; 3]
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
        self.tab = 1;
        self.node = None;
        self.redraw()
    }
    pub fn choose_force(&mut self, a: Army) {
        self.reset_selection();
        self.tab = 3;
        self.force = a;
    }
    pub fn group_select(&mut self, r: usize) -> bool {
        let n = self.g.camps[self.selected].group(r);
        if n == 0 {
            notice("Choose a group that has workers");
            return false;
        }
        if self.group != Some(r) {
            self.reset_selection();
            self.qty = n;
            self.group = Some(r)
        }
        self.tab = 2;
        true
    }
    pub fn work_here(&self, r: usize) {
        if let Some(source) = self.group {
            send(Command::Workers {
                from: self.selected,
                to: self.selected,
                source,
                role: r,
                amount: self.qty,
            })
        }
    }
    pub fn destination(&mut self, i: usize) {
        self.aim = None;
        let from = self.selected;
        if self.node.is_some() && count(self.force) > 0 {
            return self.march_now(self.w.depot(i));
        }
        if self.layer != 3 || from == i || self.group.is_none() && count(self.force) == 0 {
            self.pick(i, false);
            return;
        }
        if self.group.is_some() {
            if !self.g.owns(i) {
                notice("Workers need a friendly town hall");
                return;
            }
            self.source = i;
            self.open("transfer");
            return;
        }
        // Any province can be a target. The dialog shows the road route or the passage it needs.
        let a = self.force;
        self.pick(i, false);
        self.source = from;
        self.force = a;
        self.mission = if self.g.owns(i) {
            Mission::Transfer
        } else {
            Mission::Attack
        };
        self.open("send");
        self.select_border();
        self.frame_route()
    }
    /// Plan a march of the whole army in `from` against the selected province.
    pub fn plan_from(&mut self, from: usize) {
        if from == self.selected || self.g.provinces[from].troops == 0 {
            notice("No troops there");
            return;
        }
        self.aim = None;
        self.source = from;
        self.force = self.g.camps[from].army;
        self.mission = if self.g.owns(self.selected) {
            Mission::Transfer
        } else {
            Mission::Attack
        };
        self.open("send");
        self.redraw();
        self.frame_route()
    }
    /// A march plan is open and docked beside the map.
    pub fn planning(&self) -> bool {
        self.dialog == "send" && self.mission.armed()
    }
    /// While planning, a click on the map moves the target there and redraws the whole road.
    pub fn retarget(&mut self, i: usize) {
        if i == self.source || i == self.selected {
            return;
        }
        self.selected = i;
        self.mission = if self.g.owns(i) {
            Mission::Transfer
        } else {
            Mission::Attack
        };
        self.confirming = false;
        self.dialog_view();
        self.tools();
        self.panel();
        self.select_border();
        self.frame_route()
    }
    pub fn interact(&mut self, key: &str, i: usize, _x: f32, _y: f32) {
        if self.layer != 3 {
            return;
        }
        if key == "soldiers" || key == "hands" {
            if !self.g.owns(i) {
                return;
            }
            if self.selected != i || self.node.is_some() || !self.show {
                self.pick(i, false)
            }
            if key == "soldiers" {
                if count(self.force) == 0 {
                    self.choose_force(self.g.camps[i].army)
                }
            } else {
                self.tab = 2;
                self.reset_selection();
                if self.g.camps[i].idle() > 0 {
                    self.group_select(IDLE);
                }
            }
        } else {
            let id = self.selected;
            if !self.g.owns(id) {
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
                    } else if !self.group_select(i) {
                        self.tab = 2
                    }
                }
                "work" => return self.work_here(i),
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
                "relocate" => {
                    if let Some(source) = self.group {
                        return send(Command::Workers {
                            from: id,
                            to: self.source,
                            source,
                            role: IDLE,
                            amount: self.qty,
                        });
                    }
                }
                _ => return,
            }
        }
        self.redraw()
    }
    pub fn drop_order(&mut self, data: &str, x: f32, y: f32) {
        self.aim = None;
        if self.layer != 3 {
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
        let key = origin.split(':').next().unwrap();
        if key == "station" {
            if self.node != Some(n) || count(self.force) == 0 {
                self.reset_selection();
                self.select_action(key, "", n);
            }
        } else if key == "group" {
            if !self.group_select(n) {
                return;
            }
        } else if key == "unit" {
            if self.force[n] == 0 {
                let mut a = [0; 3];
                a[n] = self.g.camps[self.selected].army[n];
                self.choose_force(a)
            }
        } else {
            self.interact(key, n, x, y)
        }
        self.redraw();
        if target.starts_with("node:") && count(self.force) > 0 {
            self.march_now(j)
        } else if target.starts_with("pick:") && (self.group.is_some() || count(self.force) > 0) {
            self.destination(j)
        } else if self.group.is_some() {
            if target.starts_with("work:") {
                self.work_here(j)
            } else {
                notice("Drop workers on a resource, plot or town hall")
            }
        }
    }
}
