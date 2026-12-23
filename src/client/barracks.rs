//! Provincial camp and mixed-force dispatch views.
use super::{art::icon, ui::button, *};
use crate::passage::Travel;
use crate::shipping::Trip;
use std::fmt::Write;

pub fn model(name: &str) -> String {
    format!(
        r##"<svg class="mini" aria-hidden="true" viewBox="-64 -98 128 128"><use href="#m{name}"/></svg>"##
    )
}
fn cost(p: Price) -> String {
    [p.0, p.1, p.2, p.3]
        .into_iter()
        .zip(["gold", "food", "wood", "stone"])
        .filter(|(v, _)| *v != 0)
        .map(|(v, k)| format!("{v} {k}"))
        .collect::<Vec<_>>()
        .join(" · ")
}
fn action(cmd: &str, label: &str, class: &str, disabled: bool) -> String {
    format!(
        r#"<button type="button" class="{class}" data-action="{cmd}" {}>{label}</button>"#,
        if disabled { "disabled" } else { "" }
    )
}
const HINTS: [&str; 3] = [
    "Affordable line troops",
    "60% more power. Faster in an armored column",
    "Bypasses fortified defenses",
];
fn purpose(kind: Kind, scale: Scale) -> String {
    match kind.unit() {
        Some(i) => format!("Trains {}", UNITS[i]),
        None => format!("+{} defense per level", kind.bonus(scale)),
    }
}

impl App {
    pub fn pending(&self) -> usize {
        self.g.field_events().count()
            + self.g.trade.routes.len()
            + self.g.trade.shipments.len()
            + self.g.network.commerce.loads.len()
            + self
                .g
                .network
                .nodes
                .values()
                .filter(|n| n.job.is_some())
                .count()
            + self
                .g
                .network
                .spies
                .iter()
                .filter(|v| v.report.is_none())
                .count()
            + self.g.orders.len()
            + self.g.camps.iter().map(|c| c.queue.len()).sum::<usize>()
    }
    fn free_plot(&self) -> Option<usize> {
        (0..PLOTS).find(|&i| self.g.camps[self.selected].empty(i))
    }
    pub fn start_camp(&mut self) {
        if !self.g.owns(self.selected) {
            notice("Select a province you control");
            return;
        }
        self.open("");
        self.layer = 3;
        self.show = true;
        self.node = None;
        self.tab = 1;
        self.reset_selection();
        self.redraw()
    }
    pub fn camp_action(&mut self, key: &str, i: usize) {
        if key == "campgo" {
            self.pick(i, true);
            self.start_camp();
            return;
        }
        let id = self.selected;
        if !self.g.owns(id) {
            return;
        }
        if matches!(key, "tab" | "erect" | "plot") {
            self.reset_selection();
            self.show = true;
            self.node = None;
        }
        let c = &self.g.camps[id];
        match key {
            "tab" => {
                self.tab = i;
                if i == 1 && !c.empty(self.plot) {
                    self.plot = self.free_plot().unwrap_or(0)
                }
            }
            "plot" => {
                self.plot = i;
                self.tab = if c.empty(i) { 1 } else { 4 }
            }
            "erect" => {
                self.tab = 1;
                self.plot = self.free_plot().unwrap_or(0);
                if self.free_plot().is_none() {
                    notice("Select a building to clear a plot")
                }
            }
            "worker+" | "worker-" => return send(Command::Assign(id, i, key == "worker+")),
            "hire" => return send(Command::Queue(id, Task::Hire)),
            "build" => return self.begin_placement(crate::catalog::BUILDINGS[i]),
            "train" => return send(Command::Queue(id, Task::Train(i))),
            "improve" => return send(Command::Queue(id, Task::Improve(i))),
            "cancel" => return send(Command::CancelJob(id, i as u32)),
            "finish" => {
                if let Some(dt) = c.next() {
                    return send(Command::Advance(dt));
                }
            }
            "demolish" => self.tab = 5,
            "remove" => {
                self.tab = 1;
                return send(Command::ClearPlot(id, self.plot));
            }
            _ => return,
        }
        self.redraw()
    }
    pub fn army_tabs(&self) -> String {
        let mut s = self.balances();
        s += "<div class='camptabs'>";
        let current = match self.tab {
            4 | 5 => 1,
            6 => 0,
            n => n,
        };
        for (i, k) in [(1, "Build"), (3, "Troops"), (2, "Workers"), (0, "Train")] {
            s += &action(
                &format!("tab:{i}"),
                k,
                if current == i { "active" } else { "" },
                false,
            )
        }
        s += "</div>";
        s
    }
    pub fn army_ui(&self) -> String {
        let id = self.selected;
        let g = &self.g;
        let c = &g.camps[id];
        let mut s = String::from("<div class='tabbody'>");
        for a in &g.parties {
            if a.from == id || a.to == id {
                write!(
                    s,
                    "<p>{} workers → {} · {}</p>",
                    a.amount,
                    self.w.places[a.to].city(),
                    duration(a.end - g.now)
                )
                .unwrap()
            }
        }
        if !c.queue.is_empty() {
            write!(s,"<div class='queuehead'><b>Queue · {}</b>{}</div><div class='workqueue' data-scroll id='jobs-{id}'>",c.queue.len(),if self.portal{String::new()}else{action("finish","Skip to completion","tiny",false)}).unwrap();
            for (i, j) in c.queue.iter().enumerate() {
                let active = !c.queue[..i].iter().any(|a| a.task.lane() == j.task.lane());
                if j.task.construction() {
                    if active {
                        let price = crate::catalog::item(j.task.catalog_id(c).unwrap()).rush_tokens;
                        s += &action(
                            &format!("rush:{}", j.id),
                            &format!("Finish now · {price} tokens"),
                            "tiny fill",
                            g.network.regions[g.region].tokens < price,
                        )
                    }
                    s += "<small>Cancel to recover 50% of materials</small>"
                }
                write!(s,r#"<div class="job"><div><b>{}</b><small>{} · {}</small><div class="track"><i style="width:{}%"></i></div></div>{}</div>"#,j.task.label(c,g.scale),if active{"Working"}else{"Queued"},duration(c.eta(i)),100-j.left*100/j.total,button(&format!("cancel:{}",j.id),"close",&format!("Cancel {} and refund",j.task.label(c,g.scale)),"only")).unwrap()
            }
            s += "</div>"
        }
        s += &match self.tab {
            0 => self.training(),
            1 => self.build() + &self.road_list(),
            2 => self.workers(),
            3 => self.troops(),
            6 => self.rally_points(),
            _ => self.site(),
        };
        s += "</div>";
        s
    }
    fn troops(&self) -> String {
        let g = &self.g;
        let id = self.selected;
        let c = &g.camps[id];
        let n = count(self.force);
        let mut s = format!(
            "<div class='line'><b>{} troops</b><span>{} defense</span></div>",
            number(count(c.army) as i64),
            number(g.defense_at(id, [0; 3]) as i64)
        );
        for u in 0..3 {
            let max = c.army[u];
            write!(s,"<div class='pickunit'><button data-action='unit:{u}' data-drag='unit:{u}' aria-pressed='{}'>{}<div><b>{} · Lv {}</b><small>{} ready</small></div></button><input type='number' data-live='amount{u}' aria-label='{} to select' min='0' max='{max}' value='{}'></div>",self.force[u]>0,model(MODELS[u]),UNITS[u],g.levels[g.region][u],number(max as i64),UNITS[u],self.force[u]).unwrap()
        }
        write!(
            s,
            "<div class='line'><b id='chosen'>{n} selected</b>{}{}{}</div>",
            action("portion:0", "Clear", "tiny", false),
            action("portion:50", "Half", "tiny", false),
            action("portion:100", "All <kbd>A</kbd>", "tiny fill", false)
        )
        .unwrap();
        if n > 0 {
            s += "<p class='tip'>Drag onto the map or click a province</p>"
        }
        if let Some(p) = c.post {
            write!(
                s,
                "<p>{} posted · +{} cover</p>",
                roster(p.army, g.levels[g.region]),
                c.cover(g.scale)
            )
            .unwrap();
            s += &button("regroup", "flag", "Regroup", "secondary")
        }
        s += "<p class='tip'>Select troops, then tap a destination. Hold the destination for orders.</p>";
        s
    }
    fn workers(&self) -> String {
        let g = &self.g;
        let id = self.selected;
        let c = &g.camps[id];
        let mut s = format!(
            "<div class='line'><b>{} / {MAX_WORKERS} workers</b><span>{} idle · {} inbound</span></div>",
            c.workers,
            c.idle(),
            g.inbound(id)
        );
        if g.scale == Scale::Units {
            s += "<p class='tip'>Local production per hour · 36 food, 36 wood and 24 stone. Workers add to these yields.</p>";
        }
        if let Some(r) = self.group {
            write!(
                s,
                "<div class='line selection'><b>{}</b>{}<b>{}</b>{}{}{} </div>",
                JOBS[r],
                action("fewer", "−", "tiny", self.qty <= 1),
                self.qty,
                action("more", "+", "tiny", self.qty >= c.group(r)),
                action("whole", "All", "tiny", false),
                button("clear", "close", "Deselect workers", "only")
            )
            .unwrap();
            s += "<p>Assign a role below or select another city to send workers.</p>";
        }
        for r in [IDLE, 0, 1, 2, 4, 3] {
            let n = c.group(r);
            let desc = match r {
                0 => format!("+{} food/h", 12 * n),
                1 => format!("+{} wood/h", 12 * n),
                2 => format!("+{} stone/h", 12 * n),
                3 => format!("{n}× build speed"),
                4 => format!("+{} food/h · {n}/3", 24 * n),
                _ => "Ready at town hall".into(),
            };
            write!(s,"<div class='labor'><button data-action='group:{r}' data-drag='group:{r}' aria-pressed='{}' {}>{}<div><b>{n} {}</b><small>{desc}</small></div></button>",self.group==Some(r),if n==0{"disabled"}else{""},model(PEOPLE[r]),if n==1{JOBS[r].trim_end_matches('s')}else{JOBS[r]}).unwrap();
            if self.group.is_some_and(|j| j != r) {
                s += &action(
                    &format!("work:{r}"),
                    if r == IDLE { "Release" } else { "Assign" },
                    "tiny fill",
                    r == 4 && n + self.qty > 3,
                )
            }
            s += "</div>"
        }
        s += &self.quote_ui(Task::Hire, "hire", "Hire worker");
        if self.group.is_some() {
            s += "<h3>Send to</h3>";
            for i in 0..g.camps.len() {
                if i != id && g.owns(i) {
                    write!(s,"<button class='row' data-action='pick:{i}'><div><b>{}</b><small>{} places free</small></div><strong>{}</strong>{}</button>",self.w.places[i].city(),g.worker_room(i),duration(g.rules.travel(Mission::Transfer,&self.w,id,i)),icon("right")).unwrap()
                }
            }
        }
        s
    }

    pub(super) fn quote_label(&self, id: usize, t: Task) -> String {
        let g = &self.g;
        let c = &g.camps[id];
        let (price, extra, work) = g.job_quote(id, t).unwrap();
        let mut label_cost = cost(price);
        for (n, name) in extra.into_iter().zip(&crate::catalog::GOODS[3..]) {
            if n > 0 {
                write!(label_cost, " · {n} {name}").unwrap()
            }
        }
        let rate = c.rate(t).max(1);
        if matches!(t, Task::Research(_)) {
            format!("{label_cost} · Instant")
        } else {
            format!("{} · {}", label_cost, duration((work + rate - 1) / rate))
        }
    }
    fn quote_ui(&self, t: Task, cmd: &str, label: &str) -> String {
        let tip = self.quote_label(self.selected, t);
        let err = self.g.plan(self.selected, t).err();
        let note = if let Some(reason) = &err {
            format!("{tip}<br>{reason}")
        } else {
            tip
        };
        format!(
            r#"<div class="offer"><small class="{}">{note}</small>{}</div>"#,
            if err.is_some() { "missing" } else { "" },
            action(cmd, label, "tiny fill", err.is_some())
        )
    }
    fn rally_points(&self) -> String {
        let from = self.selected;
        let home = &self.w.places[from];
        let rally = self.g.camps[from].rally.unwrap_or(from);
        let mut s = String::from(
            "<p class='tip'>City recruits march here. Road buildings train on site.</p>",
        );
        let travel = Travel::Troops {
            region: self.g.region,
            target: None,
        };
        for to in
            std::iter::once(from).chain(home.neighbors.iter().copied().filter(|&n| self.g.owns(n)))
        {
            let label = self.w.places[to].city();
            let note = if to == from {
                "Stay in camp".into()
            } else {
                match self.g.passable(&self.w, from, to, travel) {
                    Ok(trip) => duration(self.g.march_time(
                        self.g.region,
                        self.g.rules.marching(&trip),
                        [0; 3],
                    )),
                    Err(_) => "No passage".into(),
                }
            };
            let selected = to == rally;
            let tail = if selected { "Selected" } else { "Choose" };
            write!(s,r#"<button class="row" data-action="rally:{to}" aria-pressed="{selected}">{}<div><b>{label}</b><small>{note}</small></div><strong>{tail}</strong></button>"#,icon(if selected{"flag"}else{"shield"})).unwrap();
        }
        if !home.neighbors.iter().any(|&n| self.g.owns(n)) {
            s += "<p class='tip'>Needs a neighboring province of yours</p>";
        }
        s += &button("tab:0", "swords", "Back to training", "secondary");
        s
    }
    fn training(&self) -> String {
        let g = &self.g;
        let c = &g.camps[self.selected];
        let destination = self.w.places[c.rally.unwrap_or(self.selected)].city();
        let mut s = format!(
            r#"<button class="rally-point" data-action="tab:6">{}<span>Rally point</span><b>{destination}</b>{}</button><p class='tip'>Upgrades: +25% strength per level, everywhere</p>"#,
            icon("flag"),
            icon("right")
        );
        for u in 0..3 {
            let kind = KINDS[u];
            let level = g.levels[g.region][u];
            write!(s,"<div class='training'><div class='train-title'>{}<div><b>{} <em>Lv {level}</em></b><small>{}</small></div></div>",model(MODELS[u]),UNITS[u],HINTS[u]).unwrap();
            if let Some(i) = c.slot(kind) {
                s += &self.quote_ui(
                    Task::Train(i),
                    &format!("train:{i}"),
                    &format!("Train +{}", g.scale.batch()[u]),
                );
                if level < LIMIT {
                    s += &self.quote_ui(
                        Task::Research(i),
                        &format!("tech:{i}:{level}"),
                        &format!("Upgrade · Lv {}", level + 1),
                    )
                } else {
                    s += "<small class='green'>Maximum unit level</small>"
                }
            } else {
                let pending = c
                    .queue
                    .iter()
                    .any(|j| matches!(j.task,Task::Build(_,k) if k==kind));
                write!(
                    s,
                    "<div class='offer'><small>{}</small>{}</div>",
                    if pending {
                        "Under construction"
                    } else {
                        "Requires a training building"
                    },
                    action(
                        &format!("build:{u}"),
                        &format!("Build {}", kind.name()),
                        "tiny",
                        pending || self.free_plot().is_none()
                    )
                )
                .unwrap()
            }
            s += "</div>"
        }
        s
    }
    fn build(&self) -> String {
        let c = &self.g.camps[self.selected];
        let slot = if c.empty(self.plot) {
            Some(self.plot)
        } else {
            self.free_plot()
        };
        let mut slots = String::from("<div class='plotstrip'>");
        for (i, p) in c.plots.iter().enumerate() {
            let title = p.map_or_else(
                || {
                    if c.empty(i) {
                        "Free".into()
                    } else {
                        "Busy".into()
                    }
                },
                |b| format!("Lv {}", b.level),
            );
            write!(slots,"<button data-action='plot:{i}' aria-pressed='{}'><b>{}</b><small>{title}</small></button>",Some(i)==slot,i+1).unwrap()
        }
        let mut s = String::from("<h3>Road structures</h3><div class='site-choices'>");
        for (id, name) in [
            ("warehouse", "Warehouse"),
            ("barricade", "Barricade"),
            ("trap", "Trap"),
        ] {
            let price = crate::catalog::item(id);
            let lock = self.g.network.regions[self.g.region].check(id).err();
            let cost = price
                .materials()
                .into_iter()
                .zip(crate::catalog::GOODS)
                .filter(|(v, _)| *v > 0)
                .map(|(v, k)| format!("{v} {k}"))
                .collect::<Vec<_>>()
                .join(" · ");
            write!(s,"<button data-action='place:{id}' {}><b>{name}</b><small>{} gold · {cost}</small><small>{}</small></button>",if lock.is_some(){"disabled"}else{""},price.gold,lock.unwrap_or_else(||format!("Place on road · {}",duration(self.g.network.regions[self.g.region].minutes(price.minutes,true))))).unwrap();
        }
        s += "</div><h3>Regional buildings</h3>";
        s += &slots;
        s += "</div>";
        s += &if let Some(i) = slot {
            format!(
                "<p class='tip'>Building on plot {} · choose an intersection on the map</p>",
                i + 1
            )
        } else {
            String::from("<p class='tip'>No free plot · pick a building to upgrade or remove</p>")
        };
        for (i, k) in KINDS.into_iter().enumerate() {
            write!(
                s,
                "<div class='structure'>{}<div><b>{}</b><small>{}</small>",
                model(k.model()),
                k.name(),
                purpose(k, self.g.scale)
            )
            .unwrap();
            if let Some(place) = c.slot(k) {
                s += &action(&format!("plot:{place}"), "Manage", "tiny corner", false);
            }
            if (k == Kind::Tower || c.slot(k).is_none())
                && let Some(plot) = slot
            {
                s += &self.quote_ui(Task::Build(plot, k), &format!("build:{i}"), "Build")
            }
            s += "</div></div>"
        }
        s
    }
    fn site(&self) -> String {
        let c = &self.g.camps[self.selected];
        let i = self.plot;
        let Some(b) = c.plots[i] else {
            if let Some(job) = c.building_job(i) {
                return format!(
                    "<p class='tip'>{} · plot {} · in the queue</p>",
                    job.task.label(c, self.g.scale),
                    i + 1
                );
            }
            return self.build();
        };
        let mut s = format!(
            "<div class='site-detail'>{}<h3>{} · Lv {}</h3><p>Plot {} · {}</p></div>",
            model(b.kind.model()),
            b.kind.name(),
            b.level,
            i + 1,
            purpose(b.kind, self.g.scale)
        );
        if let Some(a) = c.sites[i] {
            s += &button(
                &format!("node:{a}"),
                "map",
                &format!("{} · #{a}", self.w.areas[a].name),
                "secondary",
            );
        }
        if self.tab == 5 {
            s += "<p class='shortage'>Demolish? No refund. Upgrades are lost.</p>";
            s += &button("remove", "close", "Demolish", "danger");
            s += &action(&format!("plot:{i}"), "Keep", "secondary", false);
            return s;
        }
        if let Some(u) = b.kind.unit() {
            s += &self.quote_ui(
                Task::Train(i),
                &format!("train:{i}"),
                &format!("Train {} +{}", UNITS[u], self.g.scale.batch()[u]),
            );
            write!(
                s,
                "<p class='tip'>Training speed {}× · upgrade for more</p>",
                b.level
            )
            .unwrap()
        } else {
            write!(
                s,
                "<p class='tip'>+{} defense · +{} per upgrade</p>",
                b.kind.bonus(self.g.scale) * b.level as u32,
                b.kind.bonus(self.g.scale)
            )
            .unwrap()
        }
        if b.level < LIMIT {
            s += &self.quote_ui(
                Task::Improve(i),
                &format!("improve:{i}"),
                &format!("Upgrade · Lv {}", b.level + 1),
            )
        } else {
            s += "<p class='tip'>Max level</p>"
        }
        if !c.queue.iter().any(|j| j.task.site() == Some(i)) {
            s += &action("demolish", "Remove building", "textlink", false)
        }
        s
    }
    /// The march being planned and the areas it would cross without passage. An attack
    /// halts in the first local area of its target.
    pub fn march_route(&self) -> (Trip, Vec<usize>) {
        self.g
            .march_route(&self.w, self.source, self.selected, self.travel())
    }
    /// An attack or a trespass starts a conflict, so the plan asks once more.
    pub fn hostile(&self, closed: &[usize]) -> bool {
        self.mission == Mission::Attack || !closed.is_empty()
    }
    pub fn launch(&self) {
        let (_, closed) = self.march_route();
        send(Command::March {
            from: self.source,
            to: self.selected,
            kind: self.mission,
            army: self.force,
            trespass: !closed.is_empty(),
        })
    }
    pub fn plan_title(&self) -> String {
        let city = self.w.places[self.selected].city();
        match (self.mission, self.confirming) {
            (Mission::Attack, false) => format!("Attack {city}"),
            (Mission::Attack, true) => format!("Confirm attack on {city}"),
            (_, false) => format!("March to {city}"),
            _ => format!("Confirm march to {city}"),
        }
    }
    pub fn dispatch(&self) -> String {
        if self.confirming {
            return self.review();
        }
        let g = &self.g;
        let id = self.selected;
        let from = self.source;
        // Only the army the player selected marches. Clicking another army switches.
        let mut s = format!(
            "<form class='dispatch'><input type='hidden' name='form' value='march'><div class='brief'><div class='line'><b>From {}</b><span>{} troops</span></div><small>Click another army to switch</small></div>",
            self.w.places[from].city(),
            number(g.provinces[from].troops as i64)
        );
        let suggest = if self.mission == Mission::Attack {
            let none = g.suggested_force(from, id).is_none();
            action("suggest", "Win", "tiny fill", none)
        } else {
            String::new()
        };
        write!(
            s,
            "<div class='choose-force'><b>Force</b>{}{}{}{suggest}</div>",
            action("preset:0", "Clear", "tiny", false),
            action("preset:50", "Half", "tiny", false),
            action("preset:100", "All", "tiny", false)
        )
        .unwrap();
        for (i, n) in g.camps[from].army.iter().enumerate() {
            write!(s,r#"<label class="force-row">{}<span><b>{} · Lv {}</b><small>{} ready</small></span><input name="unit{i}" type="number" data-group="force" required min="0" max="{n}" value="{}"></label>"#,model(MODELS[i]),UNITS[i],g.levels[g.region][i],number(*n as i64),self.force[i]).unwrap()
        }
        write!(s, "<div id='preview'>{}</div></form>", self.forecast()).unwrap();
        if g.provinces[from].troops == 0 {
            s += &action(
                &format!("campgo:{from}"),
                "Train troops here",
                "secondary",
                false,
            )
        }
        s
    }
    /// The last look before a conflict starts: who marches where, the odds and every
    /// government that turns against you.
    fn review(&self) -> String {
        let g = &self.g;
        let (trip, closed) = self.march_route();
        let eta = self.marching(&trip);
        let n = count(self.force);
        let mut s = format!(
            "<div class='brief'><div class='line'><b>{} troops</b><span>{} gold</span></div><small>{} → {} · {} · arrives {} {}</small>{}</div>",
            number(n as i64),
            g.scale.mission_cost(self.mission, n).0,
            self.w.places[self.source].city(),
            self.w.places[self.selected].city(),
            duration(eta),
            date(g.now + eta),
            time(g.now + eta),
            self.odds()
        );
        s += &self.conquest_note(self.travel(), self.source, &trip, eta);
        for (owner, areas) in g.closed_by_owner(&self.w, &closed) {
            write!(
                s,
                "<p class='shortage'>Crosses {} of {} without passage</p>",
                crate::passage::plural(areas.len(), "area"),
                REGIONS[owner]
            )
            .unwrap()
        }
        let victim = (self.mission == Mission::Attack).then(|| g.provinces[self.selected].owner);
        let protected = victim.and_then(|b| g.hostility_check(g.region, b).err());
        if let Some(b) = victim {
            s += &self.war_line(b)
        }
        let list = self.conflicts(victim, &closed);
        if !list.is_empty() {
            write!(
                s,
                "<div class='fallout'><b>{} Conflicts at dispatch</b>{list}</div>",
                icon("alert")
            )
            .unwrap()
        }
        write!(
            s,
            "<div class='duo'>{}{}</div>",
            action("review", "Back <kbd>Esc</kbd>", "secondary", false),
            action(
                "launch",
                &format!(
                    "{} <kbd>Enter</kbd>",
                    if self.mission == Mission::Attack {
                        "Attack"
                    } else {
                        "March"
                    }
                ),
                "danger",
                protected.is_some()
            )
        )
        .unwrap();
        s
    }
    pub fn preview(&self) {
        if self.confirming {
            self.dialog_view()
        } else {
            html("preview", &self.forecast());
            self.route_view()
        }
    }
    /// Minutes the chosen force needs for a trip.
    fn marching(&self, trip: &Trip) -> i64 {
        self.g
            .march_time(self.g.region, self.g.rules.marching(trip), self.force)
    }
    /// Attacks may enter their target. Every other area on the way needs your roads or passage.
    pub fn travel(&self) -> Travel {
        Travel::Troops {
            region: self.g.region,
            target: (self.mission == Mission::Attack).then_some(self.selected),
        }
    }
    /// Route, odds and conflicts on one card. Closed areas no longer block the march: the
    /// plan names who you trespass on and asks again before dispatch.
    fn forecast(&self) -> String {
        let g = &self.g;
        let from = self.source;
        let travel = self.travel();
        let (trip, closed) = self.march_route();
        let mut s = self.route_card(travel, from, &trip, &closed);
        let outlook = self.outlook();
        let ready = outlook.is_ok();
        s += &outlook.unwrap_or_else(|why| format!("<p class='missing'>{why}</p>"));
        let victim = (self.mission == Mission::Attack).then(|| g.provinces[self.selected].owner);
        let protected = victim.and_then(|b| g.hostility_check(g.region, b).err());
        if let Some(b) = victim {
            s += &self.war_line(b)
        }
        let list = self.conflicts(victim, &closed);
        if !list.is_empty() {
            write!(
                s,
                "<div class='fallout'><b>{} Conflicts</b>{list}</div>",
                icon("alert")
            )
            .unwrap()
        }
        let label = match (self.mission, closed.is_empty()) {
            (Mission::Attack, _) => "Attack…",
            (_, false) => "March without passage…",
            _ => "March",
        };
        write!(
            s,
            "<button class='{}' type='submit' {}>{}{label}</button>",
            if self.hostile(&closed) {
                "danger"
            } else {
                "primary"
            },
            if ready && protected.is_none() {
                ""
            } else {
                "disabled"
            },
            icon(if self.mission == Mission::Attack {
                "swords"
            } else {
                "shield"
            })
        )
        .unwrap();
        if !closed.is_empty() {
            s += "<h3>Or ask for passage</h3>";
            s += &self.offers(&closed)
        }
        s
    }
    /// Battle odds of the chosen force against the current defense.
    fn odds(&self) -> String {
        let g = &self.g;
        let id = self.selected;
        let n = count(self.force);
        if self.mission != Mission::Attack || n == 0 {
            return String::new();
        }
        let battle = g.battle(g.region, id, self.force);
        let survivors = count(battle.survivors);
        let outcome = if battle.won() {
            format!(
                "−{} · {} hold {}",
                number((n - survivors) as i64),
                number(survivors as i64),
                self.w.places[id].city()
            )
        } else {
            format!("All lost · {} defenders left", number(survivors as i64))
        };
        let mut s = format!(
            "<div class='odds {}'><b>{}</b><span>{} vs {}</span></div><small>{outcome}</small>",
            if battle.won() { "win" } else { "lose" },
            if battle.won() {
                "Victory likely"
            } else {
                "Defeat likely"
            },
            number(battle.attack as i64),
            number(battle.defense as i64)
        );
        let fort = g.camps[id].fort(g.scale);
        if fort > 0 {
            write!(
                s,
                "<small>Artillery bypasses {} of {} fort</small>",
                number((self.force[2] * g.scale.penetration()).min(fort) as i64),
                number(fort as i64)
            )
            .unwrap()
        }
        s
    }
    fn outlook(&self) -> Result<String, String> {
        let g = &self.g;
        let id = self.selected;
        let from = self.source;
        let army = self.force;
        if army
            .iter()
            .zip(g.camps[from].army)
            .any(|(&n, have)| n > have)
        {
            return Err("More units than are ready".into());
        }
        let n = count(army);
        if n == 0 {
            return Err("Choose troops".into());
        }
        let cost = g.scale.mission_cost(self.mission, n).0;
        if cost > g.regions[g.region].gold {
            return Err(format!("Needs {cost} gold"));
        }
        if self.mission == Mission::Transfer && g.room(id) < n {
            return Err("Not enough room there".into());
        }
        let mut s = format!(
            "<div class='brief'><div class='line'><b>{} troops</b><span>{}</span></div><small>{} stay in {}</small>{}</div>",
            number(n as i64),
            if cost > 0 {
                format!("{cost} gold")
            } else {
                "Free".into()
            },
            number((g.provinces[from].troops - n) as i64),
            self.w.places[from].city(),
            self.odds()
        );
        if self.mission == Mission::Attack && !g.battle(g.region, id, army).won() {
            s += match g.suggested_force(from, id) {
                Some(_) => "<p class='shortage'>Too weak to win. Press Win for enough troops.</p>",
                None => "<p class='shortage'>Too weak to win from here. Pick another origin.</p>",
            }
        }
        Ok(s)
    }
}
