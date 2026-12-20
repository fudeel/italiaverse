//! Provincial camp and mixed-force dispatch views.
use super::{art::icon, ui::button, *};
use crate::passage::Travel;
use std::fmt::Write;

pub fn model(name: &str) -> String {
    format!(
        r##"<svg class="mini" aria-hidden="true" viewBox="-64 -98 128 128"><use href="#m{name}"/></svg>"##
    )
}
fn cost(p: Price) -> String {
    [p.0, p.1, p.2, p.3]
        .into_iter()
        .zip(["gold", "food", "timber", "stone"])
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
    "Each gunner bypasses 4 fort defense",
];
const USES: [&str; 5] = [
    "Trains infantry",
    "Deploys armor",
    "Trains artillery",
    "+450 defense per level",
    "+1,200 defense per level",
];

impl App {
    pub fn pending(&self) -> usize {
        self.g.field_events().count()
            + self.g.trade.routes.len()
            + self.g.trade.shipments.len()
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
        self.local = true;
        self.tab = 0;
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
            self.local = key != "tab" || i != 3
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
            "build" => {
                let slot = if c.empty(self.plot) {
                    Some(self.plot)
                } else {
                    self.free_plot()
                };
                if let Some(slot) = slot {
                    return send(Command::Queue(id, Task::Build(slot, KINDS[i])));
                }
            }
            "train" => return send(Command::Queue(id, Task::Train(i))),
            "tech" => return send(Command::Queue(id, Task::Research(i))),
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
        let g = &self.g;
        let c = &g.camps[self.selected];
        let mut s = String::from("<div class='stock'>");
        for (k, v) in [
            ("Gold", g.regions[g.region].gold),
            ("Food", c.stores[0] / 5),
            ("Timber", c.stores[1] / 5),
            ("Stone", c.stores[2] / 5),
        ] {
            write!(s, "<div><small>{k}</small><b>{}</b></div>", number(v)).unwrap()
        }
        s += "</div><div class='camptabs'>";
        let current = match self.tab {
            4 | 5 => 1,
            6 => 0,
            n => n,
        };
        for (i, k) in [(3, "Troops"), (2, "Workers"), (1, "Build"), (0, "Train")] {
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
            write!(s,"<div class='queuehead'><b>Queue · {}</b>{}</div><div class='workqueue' data-scroll id='jobs-{id}'>",c.queue.len(),action("finish","Skip to completion","tiny",false)).unwrap();
            for (i, j) in c.queue.iter().enumerate() {
                let active = !c.queue[..i].iter().any(|a| a.task.lane() == j.task.lane());
                write!(s,r#"<div class="job"><div><b>{}</b><small>{} · {}</small><div class="track"><i style="width:{}%"></i></div></div>{}</div>"#,j.task.label(c),if active{"Working"}else{"Queued"},duration(c.eta(i)),100-j.left*100/j.total,button(&format!("cancel:{}",j.id),"close",&format!("Cancel {} and refund",j.task.label(c)),"only")).unwrap()
            }
            s += "</div>"
        }
        s += &match self.tab {
            0 => self.training(),
            1 => self.build(),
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
            "<div class='line'><b>{} troops</b><span>{} defense</span></div><p>Choose your force, then drag it to any highlighted province or pick a target below. The best road appears at once. Review the march before dispatch.</p>",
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
            action("portion:100", "All", "tiny fill", false)
        )
        .unwrap();
        if let Some(p) = c.post {
            write!(
                s,
                "<p>{} posted · +{} cover defense</p>",
                roster(p.army, g.levels[g.region]),
                c.cover()
            )
            .unwrap();
            s += &button("regroup", "flag", "Regroup at town hall", "secondary")
        }
        if self.local {
            s += "<p>Click open ground to position one detachment. A radar post or bunker adds 10% of its headcount to defense.</p>"
        } else {
            s += &button(
                "view:1",
                "focus",
                "Position troops in province",
                "secondary",
            )
        }
        s += "<h3>March routes</h3>";
        s += &self.march_list();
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
        if let Some(r) = self.group {
            write!(s,"<div class='line selection'><b>{}</b>{}<b>{}</b>{}{}{} </div><p>Choose a work site on the province map or send this group to another town.</p>",JOBS[r],action("fewer","−","tiny",self.qty<=1),self.qty,action("more","+","tiny",self.qty>=c.group(r)),action("whole","All","tiny",false),button("clear","close","Deselect workers","only")).unwrap();
            s += &if self.local {
                button("view:0", "map", "Choose destination in Italy", "secondary")
            } else {
                button("view:1", "focus", "Return to local work sites", "secondary")
            }
        } else {
            s += "<p>Choose workers below or drag a group on the province map. Each group can be split before reassignment.</p>"
        }
        for r in [IDLE, 0, 1, 2, 4, 3] {
            let n = c.group(r);
            let desc = match r {
                0 => format!("+{} food/h", 12 * n),
                1 => format!("+{} timber/h", 12 * n),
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
            s += "<h3>Transfer to town hall</h3>";
            for i in 0..g.camps.len() {
                if i != id && g.owns(i) {
                    write!(s,"<button class='row' data-action='pick:{i}'><div><b>{}</b><small>{} places free</small></div><strong>{}</strong>{}</button>",self.w.places[i].city(),g.worker_room(i),duration(g.rules.travel(Mission::Transfer,&self.w,id,i)),icon("right")).unwrap()
                }
            }
        }
        s
    }

    fn quote_ui(&self, t: Task, cmd: &str, label: &str) -> String {
        let g = &self.g;
        let id = self.selected;
        let c = &g.camps[id];
        let (price, work) = c.quote(t, g.levels[g.region]).unwrap();
        let rate = c.rate(t).max(1);
        let tip = format!("{} · {}", cost(price), duration((work + rate - 1) / rate));
        let err = g.plan(id, t).err();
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
            "<p>Choose where new troops gather. Each company marches there when training finishes. Troops already stationed here stay put.</p>",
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
                    Ok(trip) => format!(
                        "{} away by infantry",
                        duration(self.g.rules.marching(&trip))
                    ),
                    Err(_) => "No permitted route".into(),
                }
            };
            let selected = to == rally;
            let tail = if selected { "Selected" } else { "Choose" };
            write!(s,r#"<button class="row" data-action="rally:{to}" aria-pressed="{selected}">{}<div><b>{label}</b><small>{note}</small></div><strong>{tail}</strong></button>"#,icon(if selected{"flag"}else{"shield"})).unwrap();
        }
        if !home.neighbors.iter().any(|&n| self.g.owns(n)) {
            s += "<p>You need a friendly neighboring province to rally elsewhere.</p>";
        }
        s += &button("tab:0", "swords", "Back to training", "secondary");
        s
    }
    fn training(&self) -> String {
        let g = &self.g;
        let c = &g.camps[self.selected];
        let destination = self.w.places[c.rally.unwrap_or(self.selected)].city();
        let mut s = format!(
            r#"<button class="rally-point" data-action="tab:6">{}<span>Rally point</span><b>{destination}</b>{}</button><p>Each upgrade adds 25% base strength to that troop type across your region.</p>"#,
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
                    &format!("Train +{}", BATCH[u]),
                );
                if level < LIMIT {
                    s += &self.quote_ui(
                        Task::Research(i),
                        &format!("tech:{i}"),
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
                    action("erect", &format!("Build {}", kind.name()), "tiny", pending)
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
        let mut s = if let Some(i) = slot {
            format!(
                "<p><b>Plot {} selected.</b> Choose a building below, or tap another empty plot to change location.</p>",
                i + 1
            )
        } else {
            String::from("<p>All plots occupied. Select a building to upgrade or remove it.</p>")
        };
        for (i, k) in KINDS.into_iter().enumerate() {
            write!(
                s,
                "<div class='structure'>{}<div><b>{}</b><small>{}</small>",
                model(k.model()),
                k.name(),
                USES[i]
            )
            .unwrap();
            if let Some(place) = c.slot(k)
                && k != Kind::Tower
            {
                s += &action(&format!("plot:{place}"), "Manage", "tiny corner", false);
            } else if let Some(plot) = slot {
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
                    "<p>{} on plot {}. Builders are working through your queue. Use Skip to completion to advance the clock.</p>",
                    job.task.label(c),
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
            USES[b.kind as usize]
        );
        if self.tab == 5 {
            s += "<p>Demolishing frees the plot permanently. You lose this building and its upgrades. No resources are refunded.</p>";
            s += &button("remove", "close", "Confirm demolition", "danger");
            s += &action(&format!("plot:{i}"), "Keep building", "secondary", false);
            return s;
        }
        if b.kind.unit().is_some() {
            s += &button("tab:0", "swords", "Train and upgrade troops", "primary");
            s += "<p>Upgrading this building speeds up future training here. Level 2 doubles speed and level 3 triples it.</p>"
        } else {
            write!(
                s,
                "<p>This building adds {} defense. Each upgrade adds another {}.</p>",
                b.kind.bonus() * b.level as u32,
                b.kind.bonus()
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
            s += "<p>Maximum building level reached.</p>"
        }
        if !c.queue.iter().any(|j| j.task.site() == Some(i)) {
            s += &action("demolish", "Remove building", "textlink", false)
        }
        s
    }
    fn march_list(&self) -> String {
        let mut s = String::from(
            "<p>Bordering provinces. Drag troops onto the map to reach any other province by road.</p>",
        );
        for &i in &self.w.places[self.selected].neighbors {
            let own = self.g.owns(i);
            let action = if own { "Reinforce" } else { "Attack" };
            write!(s,r#"<button class="row" data-action="target:{i}">{}<div><b>{action} {}</b><small>{}</small></div><strong>{} {}</strong>{}</button>"#,icon(if own{"shield"}else{"swords"}),self.w.places[i].city(),REGIONS[self.g.provinces[i].owner],number(if own{self.g.provinces[i].troops}else{self.g.defense_at(i,[0;3])}as i64),if own{"troops"}else{"defense"},icon("right")).unwrap()
        }
        s
    }
    pub fn dispatch(&self, ids: Vec<usize>) -> String {
        let g = &self.g;
        let id = self.selected;
        let from = self.source;
        let mut s = String::from(
            "<form class='dispatch'><input type='hidden' name='form' value='march'><div class='fields'><label>March from<select data-change='origin'>",
        );
        let travel = self.travel();
        for n in ids {
            let open = g.route(&self.w, n, id, travel).1.is_empty();
            write!(
                s,
                "<option value='{n}' {}>{} · {} troops{}</option>",
                if from == n { "selected" } else { "" },
                self.w.places[n].city(),
                number(g.provinces[n].troops as i64),
                if open { "" } else { " · needs passage" }
            )
            .unwrap()
        }
        let suggest = if self.mission == Mission::Attack {
            action("suggest", "Suggest", "tiny fill", false)
        } else {
            String::new()
        };
        write!(
            s,
            "</select></label></div><div class='choose-force'><b>To {}</b>{}{}{}{suggest}</div>",
            self.w.places[id].city(),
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
    pub fn preview(&self) {
        html("preview", &self.forecast());
        self.route_view()
    }
    /// Attacks may enter their target. Every other area on the way needs your roads or passage.
    pub fn travel(&self) -> Travel {
        Travel::Troops {
            region: self.g.region,
            target: (self.mission == Mission::Attack).then_some(self.selected),
        }
    }
    /// The route comes first. Dispatch stays disabled until a permitted road exists.
    fn forecast(&self) -> String {
        let g = &self.g;
        let from = self.source;
        let travel = self.travel();
        let (trip, closed) = g.route(&self.w, from, self.selected, travel);
        let mut s = self.route_card(travel, from, &trip, &closed);
        let outlook = self.outlook();
        let ready = outlook.is_ok() && closed.is_empty();
        s += &outlook.unwrap_or_else(|why| format!("<p>{why}</p>"));
        write!(
            s,
            "<button class='primary' type='submit' {}>Dispatch troops</button>",
            if ready { "" } else { "disabled" }
        )
        .unwrap();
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
            return Err("You selected more units than are ready.".into());
        }
        let n = count(army);
        if n == 0 {
            return Err("Select troops to see the forecast.".into());
        }
        let left = number((g.provinces[from].troops - n) as i64);
        let mut s = format!(
            "<b>{} troops · {} gold</b>",
            number(n as i64),
            self.mission.cost(n).0
        );
        if self.mission == Mission::Attack {
            let battle = g.battle(g.region, id, army);
            let survivors = count(battle.survivors);
            let outcome = if battle.won() {
                format!(
                    "{} losses · {} occupy {}",
                    number((n - survivors) as i64),
                    number(survivors as i64),
                    self.w.places[id].city()
                )
            } else {
                format!(
                    "All attackers lost · {} defenders remain",
                    number(survivors as i64)
                )
            };
            write!(
                s,
                "<div class='{}'>{} attack vs {} defense · {}</div><small>{outcome}</small>",
                if battle.won() { "green" } else { "missing" },
                number(battle.attack as i64),
                number(battle.defense as i64),
                if battle.won() {
                    "Favored"
                } else {
                    "Likely defeat"
                }
            )
            .unwrap();
            let fort = g.camps[id].fort();
            if fort > 0 {
                write!(
                    s,
                    "<small>Artillery bypasses {} of {} fort defense.</small>",
                    number((army[2] * 4).min(fort) as i64),
                    number(fort as i64)
                )
                .unwrap()
            }
            s += "<small>Estimates use current conditions. Combat resolves on arrival.</small>";
            s += &self.fallout(g.provinces[id].owner);
        } else if g.room(id) < n {
            s += "<div class='missing'>The destination has too little space.</div>";
        }
        write!(
            s,
            "<small>{left} stay behind in {}.</small>",
            self.w.places[from].city()
        )
        .unwrap();
        if self.mission.cost(n).0 > g.regions[g.region].gold {
            s += "<div class='missing'>Not enough gold for this attack.</div>"
        }
        Ok(s)
    }
}
