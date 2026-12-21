use super::{barracks::model, *};
use std::fmt::Write;
pub const PEOPLE: [&str; 6] = ["farmer", "logger", "mason", "worker", "ship", "worker"];
impl App {
    pub fn field(&self) {
        if !self.local || self.layer != 3 || !self.g.owns(self.selected) {
            html("field", "");
            return;
        }
        let id = self.selected;
        let g = &self.g;
        let c = &g.camps[id];
        let mut s = String::from(
            "<div id='ground' data-drop='ground' data-action='ground'><svg class='paths' viewBox='0 0 100 100' preserveAspectRatio='none'><path d='M10 25L29 31 49 25 69 31 89 25M10 70L29 65 49 71 69 65 89 70M29 31L49 48 69 31M29 65L49 48 69 65M49 25V85'/></svg>",
        );
        write!(s, "<span hidden data-town='{id}'></span>").unwrap();
        for (i, (x, y)) in LOTS.into_iter().enumerate() {
            let job = c.building_job(i);
            let current = self.plot == i && matches!(self.tab, 1 | 4 | 5);
            let (picture, label) = if let Some(j) = job {
                let kind = match j.task {
                    Task::Build(_, b) => b,
                    _ => c.plots[i].unwrap().kind,
                };
                (
                    model(kind.model()),
                    format!("{} · {}%", kind.name(), 100 - j.left * 100 / j.total),
                )
            } else if let Some(b) = c.plots[i] {
                (
                    model(b.kind.model()),
                    format!("{} · Lv {}", b.kind.name(), b.level),
                )
            } else {
                (
                    format!("<span class='empty'>{}</span>", art::icon("plus")),
                    format!("Plot {}", i + 1),
                )
            };
            write!(s,"<button class='node lot' style='left:{x}%;top:{y}%' data-action='plot:{i}' data-drop='work:3' aria-pressed='{current}'>{picture}<b>{label}</b></button>").unwrap()
        }
        for (r, x, y, pic) in [
            (0, 10, 70, "farm"),
            (1, 10, 25, "forest"),
            (2, 89, 25, "quarry"),
            (3, 78, 48, "worker"),
            (4, 89, 70, "pond"),
            (IDLE, 49, 48, "hall"),
        ] {
            let n = c.group(r);
            let drag = if n > 0 {
                format!("data-drag='group:{r}'")
            } else {
                String::new()
            };
            write!(s,"<button class='node resource' data-count='{n}' style='left:{x}%;top:{y}%' data-action='site:{r}' data-drop='work:{r}' {drag} aria-pressed='{}'>{}{}<b>{} <em>{n}</em></b></button>",self.group==Some(r),model(pic),if n==0||r==3{String::new()}else{model(PEOPLE[r])},SITES[r]).unwrap()
        }
        for (u, &n) in c.army.iter().enumerate() {
            if n > 0 {
                write!(s,"<button class='node squad' style='left:{}%;top:88%' data-action='unit:{u}' data-drag='unit:{u}' aria-pressed='{}'>{}<b>{} · Lv {}</b></button>",25+u*24,self.force[u]>0,model(MODELS[u]),number(n as i64),g.levels[g.region][u]).unwrap()
            }
        }
        if let Some(p) = c.post {
            write!(s,"<button class='node posted' style='left:{}%;top:{}%' data-action='posted' data-drag='posted'>{}<b>⚑ {} · +{}</b></button>",p.x,p.y,model(MODELS[main_unit(p.army)]),count(p.army),c.cover()).unwrap()
        }
        s += "</div>";
        html("field", &s)
    }
    pub fn reset_selection(&mut self) {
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
        if self.fortify.is_some() {
            self.set_fortify(None)
        }
        self.open("");
        self.reset_selection();
        self.layer = id;
        if self.tracking.take().is_some() {
            self.focus(self.selected);
        }
        self.view();
        self.local = false;
        self.tab = 3;
        self.show = true;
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
    pub fn post_force(&self, mut x: f32, mut y: f32) {
        // Preserve the plot hit area. A post on the building sits beside the gate.
        for (px, py) in LOTS {
            let (a, b) = (px as f32, py as f32);
            if (x - a).abs() < 8. && (y - b).abs() < 9. {
                x = a + if a < 50. { 9. } else { -9. };
                y = b - 4.;
                break;
            }
        }
        if count(self.force) == 0 {
            notice("Select soldiers first");
            return;
        }
        send(Command::Deploy(
            self.selected,
            Some(Post {
                army: self.force,
                x: x.round().clamp(6., 94.) as u8,
                y: y.round().clamp(8., 90.) as u8,
            }),
        ))
    }
    pub fn destination(&mut self, i: usize) {
        self.aim = None;
        let from = self.selected;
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
    pub fn interact(&mut self, key: &str, i: usize, x: f32, y: f32) {
        if self.layer != 3 {
            return;
        }
        if key == "soldiers" || key == "hands" {
            if !self.g.owns(i) {
                return;
            }
            if self.selected != i {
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
                } else {
                    self.local = true
                }
            }
        } else {
            let id = self.selected;
            if !self.g.owns(id) {
                return;
            }
            let c = &self.g.camps[id];
            match key {
                "clear" => self.reset_selection(),
                "view" => self.local = i == 1,
                "ground" => {
                    if count(self.force) > 0 {
                        return self.post_force(x, y);
                    }
                    self.reset_selection()
                }
                "posted" => {
                    if let Some(p) = c.post {
                        self.choose_force(p.army)
                    }
                }
                "regroup" => return send(Command::Deploy(id, None)),
                "unit" => {
                    let mut a = self.force;
                    a[i] = if a[i] > 0 { 0 } else { c.army[i] };
                    self.choose_force(a)
                }
                "portion" => self.choose_force(resize(
                    c.army,
                    (count(c.army) as u64 * i as u64 / 100) as u32,
                )),
                "site" if self.group.is_some_and(|r| r != i) => return self.work_here(i),
                "site" | "group" => {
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
        if key == "group" {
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
        if target.starts_with("pick:") && (self.group.is_some() || count(self.force) > 0) {
            self.destination(j)
        } else if self.group.is_some() {
            if target.starts_with("work:") {
                self.work_here(j)
            } else {
                notice("Drop workers on a resource, plot or town hall")
            }
        } else if self.local {
            self.post_force(x, y)
        }
    }
}
