//! The province panel: buildings, army, workers and city life, one tab each.
use super::{art::icon, ui::button, *};
use crate::catalog::GOODS;
use crate::passage::Travel;
use std::fmt::Write;

pub fn model(name: &str) -> String {
    format!(
        r##"<svg class="mini" aria-hidden="true" viewBox="-64 -98 128 128"><use href="#m{name}"/></svg>"##
    )
}
fn action(cmd: &str, label: &str, class: &str, disabled: bool) -> String {
    format!(
        r#"<button type="button" class="{class}" data-action="{cmd}" {}>{label}</button>"#,
        if disabled { "disabled" } else { "" }
    )
}
const HINTS: [&str; BRANCHES] = [
    "On foot. Can take cities",
    "Vehicle. Beats troops on foot",
    "Vehicle. Beats fortifications",
    "On foot. At their best in rain, fog and snow",
    "Vehicle. Fast and strong in the rain",
];
pub fn purpose(kind: Kind, scale: Scale) -> String {
    match kind.unit() {
        Some(i) => match kind.specialist() {
            Some(j) => format!(
                "Trains {} and {}",
                UNITS[i].to_lowercase(),
                UNITS[j].to_lowercase()
            ),
            None => format!("Trains {}", UNITS[i].to_lowercase()),
        },
        None => format!("+{} defense a level", kind.bonus(scale)),
    }
}
/// The tab that shows a task's progress.
fn desk(task: Task) -> usize {
    match task {
        Task::Build(..) | Task::Improve(_) => 1,
        Task::Train(_) | Task::Special(_) | Task::Research(_) => 3,
        Task::Hire => 2,
    }
}

impl App {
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
            "worker+" | "worker-" => {
                let (source, role) = if key == "worker+" {
                    (IDLE, i)
                } else {
                    (i, IDLE)
                };
                return send(Command::Workers {
                    from: id,
                    to: id,
                    source,
                    role,
                    amount: 1,
                });
            }
            "hire" => return send(Command::Queue(id, Task::Hire)),
            "build" => return self.begin_placement(crate::catalog::BUILDINGS[i]),
            "train" => return send(Command::Queue(id, Task::Train(i))),
            "special" => return send(Command::Queue(id, Task::Special(i))),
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
    /// Sites, training details and rally points belong to the tab that opened them.
    fn desk(&self) -> usize {
        match self.tab {
            4 | 5 => 1,
            0 | 6 => 3,
            n => n,
        }
    }
    pub fn army_tabs(&self) -> String {
        let c = &self.g.camps[self.selected];
        let mut s = self.balances() + "<div class='camptabs'>";
        for (i, k) in [(1, "Build"), (3, "Army"), (2, "Workers"), (7, "City")] {
            let busy = c.queue.iter().any(|j| desk(j.task) == i);
            let idle = i == 2 && c.idle() > 0;
            s += &action(
                &format!("tab:{i}"),
                &format!(
                    "{k}{}",
                    if busy || idle {
                        "<i class='dot'></i>"
                    } else {
                        ""
                    }
                ),
                if self.desk() == i { "active" } else { "" },
                false,
            )
        }
        s + "</div>"
    }
    pub fn army_ui(&self) -> String {
        let queue = self.queue();
        let body = match self.tab {
            0 | 3 => self.army(),
            2 => self.workers(),
            4 | 5 => self.site(),
            6 => self.rally_points(),
            7 => self.city(),
            _ => self.build(),
        };
        format!("<div class='tabbody'>{queue}{body}</div>")
    }
    /// Work under way on this tab.
    fn queue(&self) -> String {
        let g = &self.g;
        let c = &g.camps[self.selected];
        let mut s = String::new();
        for (i, j) in c
            .queue
            .iter()
            .enumerate()
            .filter(|(_, j)| desk(j.task) == self.desk())
        {
            let active = !c.queue[..i].iter().any(|a| a.task.lane() == j.task.lane());
            let label = j.task.label(c, g.scale);
            let mut ops = String::new();
            if j.task.construction() && active {
                let price = crate::catalog::item(j.task.catalog_id(c).unwrap()).rush_tokens;
                ops += &action(
                    &format!("rush:{}", j.id),
                    &format!("Finish · {price} {}", icon("token")),
                    "tiny",
                    g.network.regions[g.region].tokens < price,
                )
            }
            let refund = if j.task.construction() {
                "Cancel · half of the materials back"
            } else {
                "Cancel and refund"
            };
            ops += &button(&format!("cancel:{}", j.id), "close", refund, "only");
            write!(s,r#"<div class="job"><div><b>{label}</b><small>{}{}</small><div class="track"><i style="width:{}%"></i></div></div>{ops}</div>"#,if active{""}else{"Waiting · "},duration(c.eta(i)),100-j.left*100/j.total).unwrap()
        }
        if s.is_empty() {
            s
        } else {
            format!(
                "<div class='workqueue' data-scroll id='jobs-{}'>{s}</div>",
                self.selected
            )
        }
    }
    fn workers(&self) -> String {
        let g = &self.g;
        let id = self.selected;
        let c = &g.camps[id];
        let mut s = String::new();
        if let Some(r) = self.group {
            write!(
                s,
                "<div class='line selection'><b>Send {}</b>{}<b>{}</b>{}{}</div>",
                JOBS[r].to_lowercase(),
                action("fewer", "−", "tiny", self.qty <= 1),
                self.qty,
                action("more", "+", "tiny", self.qty >= c.group(r)),
                button("clear", "close", "Keep them here", "only")
            )
            .unwrap();
            for i in (0..g.camps.len()).filter(|&i| i != id && g.owns(i)) {
                write!(s,"<button class='row' data-action='pick:{i}'><div><b>{}</b><small>Room for {}</small></div><strong>{}</strong>{}</button>",self.w.places[i].city(),g.worker_room(i),duration(g.rules.travel(Mission::Transfer,&self.w,id,i)),icon("right")).unwrap()
            }
            return s;
        }
        write!(
            s,
            "<div class='line'><b>{} workers</b><span>{}</span></div>",
            c.workers,
            match c.idle() {
                0 => "All at work".into(),
                n => format!("{n} idle"),
            }
        )
        .unwrap();
        for r in [0, 4, 1, 2, 3] {
            let n = c.group(r);
            let gain = match r {
                0 => format!("+{} food an hour", 12 * n),
                1 => format!("+{} wood an hour", 12 * n),
                2 => format!("+{} stone an hour", 12 * n),
                3 => format!("Builds {n}× as fast"),
                _ => format!("+{} food an hour · up to 3", 24 * n),
            };
            write!(
                s,
                "<div class='labor'>{}<div><b>{}</b><small>{gain}</small></div>{}<strong>{n}</strong>{}</div>",
                model(PEOPLE[r]),
                JOBS[r],
                action(&format!("worker-:{r}"), "−", "tiny", n == 0),
                action(
                    &format!("worker+:{r}"),
                    "+",
                    "tiny",
                    c.idle() == 0 || r == 4 && n >= 3
                )
            )
            .unwrap()
        }
        s += &self.offer(
            "worker",
            "Worker",
            "One more pair of hands",
            Task::Hire,
            "hire",
            "Hire worker",
        );
        if c.idle() > 0 && (0..g.camps.len()).any(|i| i != id && g.owns(i)) {
            s += &button(
                &format!("group:{IDLE}"),
                "right",
                "Send idle workers to another city",
                "secondary",
            )
        }
        for p in g.parties.iter().filter(|p| p.region == g.region) {
            if p.from != id && p.to != id {
                continue;
            }
            write!(
                s,
                "<div class='line'><b>{} on the way to {}</b><span>{}</span>{}</div>",
                p.amount,
                self.w.places[p.to].city(),
                duration(p.end - g.now),
                region::action(
                    Command::Recall {
                        from: p.from,
                        to: p.to,
                        end: p.end
                    },
                    "Turn back"
                )
            )
            .unwrap()
        }
        s
    }
    /// A price as icons. What the player lacks stands out.
    pub(super) fn price_tag(&self, i: usize, gold: i64, goods: [i64; 8], minutes: i64) -> String {
        let g = &self.g;
        let r = g.region;
        let mut s = String::from("<span class='price'>");
        let mut coin = |k: &str, name: &str, n: i64, have: i64| {
            if n > 0 {
                write!(
                    s,
                    "<span class='{}' title='{name}'>{}{n}</span>",
                    if have < n { "short" } else { "" },
                    icon(k)
                )
                .unwrap()
            }
        };
        coin("coins", "Gold", gold, g.regions[r].gold);
        for (k, n) in goods.into_iter().enumerate() {
            coin(art::GOOD_ICONS[k], GOODS[k], n, g.available_stock(r, i, k))
        }
        if minutes > 0 {
            write!(
                s,
                "<span title='Time'>{}{}</span>",
                icon("clock"),
                duration(minutes)
            )
            .unwrap()
        }
        s + "</span>"
    }
    pub(super) fn quote_label(&self, i: usize, t: Task) -> String {
        let (price, extra, work) = self.g.job_quote(i, t).unwrap();
        let rate = self.g.camps[i].rate(t).max(1);
        let [oil, iron, bullion, chips, silicon] = extra;
        self.price_tag(
            i,
            price.0,
            [
                price.1, price.2, price.3, oil, iron, bullion, chips, silicon,
            ],
            (work + rate - 1) / rate,
        )
    }
    /// One line of a tab: what it is, what it costs and the button that does it.
    fn offer(
        &self,
        key: &str,
        title: &str,
        detail: &str,
        t: Task,
        cmd: &str,
        label: &str,
    ) -> String {
        let err = self.g.plan(self.selected, t).err();
        format!(
            "<div class='structure'>{}<div><b>{title}</b><small>{detail}</small>{}{}</div>{}</div>",
            model(key),
            self.quote_label(self.selected, t),
            err.as_ref().map_or(String::new(), |why| format!(
                "<small class='missing'>{why}</small>"
            )),
            action(cmd, label, "tiny fill", err.is_some())
        )
    }
    /// Whether a region has researched one of the branches.
    pub fn trains(&self, r: usize, u: usize) -> bool {
        let d = &self.g.network.regions[r];
        d.check(crate::catalog::BRANCH[u]).is_ok()
    }
    /// The weather specialists of a training building. Without their research the offer says
    /// what is missing.
    fn specialists(&self, u: usize, slot: Option<usize>) -> String {
        let g = &self.g;
        let title = format!("{} {}", g.camps[self.selected].army[u], UNITS[u]);
        match slot {
            Some(i) => self.offer(
                MODELS[u],
                &title,
                HINTS[u],
                Task::Special(i),
                &format!("special:{i}"),
                &format!("Train +{}", g.scale.batch()[u]),
            ),
            None => format!(
                "<div class='structure'>{}<div><b>{title}</b><small>{}</small></div></div>",
                model(MODELS[u]),
                HINTS[u]
            ),
        }
    }
    fn rally_points(&self) -> String {
        let from = self.selected;
        let home = &self.w.places[from];
        let rally = self.g.camps[from].rally.unwrap_or(from);
        let mut s = String::from("<div class='line'><b>New troops go to</b></div>");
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
                    Ok(trip) => {
                        let one = crate::camp::infantry(1);
                        duration(self.g.journey(&self.w, self.g.region, &trip, one, 0.))
                    }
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
        s += &button("tab:3", "swords", "Back", "secondary");
        s
    }
    fn army(&self) -> String {
        let g = &self.g;
        let id = self.selected;
        let c = &g.camps[id];
        let men = count(c.army);
        let elsewhere = (0..g.camps.len())
            .any(|i| i != id && g.owns(i) && g.provinces[i].troops > 0)
            || g.network
                .nodes
                .iter()
                .any(|(&a, n)| count(n.army) > 0 && g.military_owner(&self.w, a) == g.region);
        let mut s = format!(
            "<div class='line'><b>{} troops</b><span>{} defense</span></div><div class='duo'>{}{}</div>",
            number(men as i64),
            number(g.defense_at(id, Army::default()) as i64),
            action(
                &format!("soldiers:{id}"),
                &format!("{}Move army", icon("swords")),
                "primary",
                men == 0
            ),
            action(
                &format!("gather:{id}"),
                &format!("{}Call all here", icon("flag")),
                "secondary",
                !elsewhere
            )
        );
        for u in 0..3 {
            let kind = KINDS[u];
            let level = g.levels[g.region][u];
            let title = format!("{} {} <em>Lv {level}</em>", c.army[u], UNITS[u]);
            if let Some(i) = c.slot(kind) {
                s += &self.offer(
                    MODELS[u],
                    &title,
                    HINTS[u],
                    Task::Train(i),
                    &format!("train:{i}"),
                    &format!("Train +{}", g.scale.batch()[u]),
                );
                if level < LIMIT {
                    let t = Task::Research(i);
                    let err = g.plan(id, t).err();
                    write!(
                        s,
                        "<div class='offer'><small title='{}'>+25% strength everywhere {}</small>{}</div>",
                        err.clone().unwrap_or_default(),
                        self.quote_label(id, t),
                        action(
                            &format!("tech:{i}:{level}"),
                            &format!("Upgrade to Lv {}", level + 1),
                            "tiny",
                            err.is_some()
                        )
                    )
                    .unwrap()
                }
            } else {
                let pending = c
                    .queue
                    .iter()
                    .any(|j| matches!(j.task,Task::Build(_,k) if k==kind));
                write!(
                    s,
                    "<div class='structure'>{}<div><b>{title}</b><small>{}</small></div>{}</div>",
                    model(MODELS[u]),
                    if pending {
                        format!("{} under construction", kind.name())
                    } else {
                        format!("Needs a {}", kind.name().to_lowercase())
                    },
                    action(
                        &format!("build:{u}"),
                        "Build it",
                        "tiny",
                        pending || self.free_plot().is_none()
                    )
                )
                .unwrap()
            }
            if let Some(v) = kind.specialist()
                && (c.slot(kind).is_some() || c.army[v] > 0)
            {
                s += &self.specialists(v, c.slot(kind))
            }
        }
        if let Some(p) = c.post {
            write!(
                s,
                "<div class='line'><b>{} posted</b><span>+{} cover</span>{}</div>",
                count(p.army),
                c.cover(g.scale),
                action("regroup", "Regroup", "tiny", false)
            )
            .unwrap()
        }
        write!(
            s,
            "<button class='rally-point' data-action='tab:6'>{}<span>New troops go to</span><b>{}</b>{}</button>",
            icon("flag"),
            self.w.places[c.rally.unwrap_or(id)].city(),
            icon("right")
        )
        .unwrap();
        s
    }
    fn build(&self) -> String {
        let g = &self.g;
        let c = &g.camps[self.selected];
        let slot = if c.empty(self.plot) {
            Some(self.plot)
        } else {
            self.free_plot()
        };
        let free = (0..PLOTS).filter(|&i| c.empty(i)).count();
        let mut s = format!(
            "<div class='line'><b>Buildings</b><span>{free} of {PLOTS} plots free</span></div>"
        );
        for (i, b) in c.plots.iter().enumerate() {
            let Some(b) = b else { continue };
            let title = format!(
                "<button class='name' data-action='plot:{i}'>{} <em>Lv {}</em></button>",
                b.kind.name(),
                b.level
            );
            let detail = purpose(b.kind, g.scale);
            let key = b.kind.model();
            if b.level < LIMIT {
                s += &self.offer(
                    key,
                    &title,
                    &detail,
                    Task::Improve(i),
                    &format!("improve:{i}"),
                    "Upgrade",
                )
            } else {
                write!(s, "<div class='structure'>{}<div><b>{title}</b><small>{detail} · highest level</small></div></div>", model(key)).unwrap()
            }
        }
        for (i, k) in KINDS.into_iter().enumerate() {
            if (k == Kind::Tower || c.slot(k).is_none())
                && let Some(plot) = slot
            {
                s += &self.offer(
                    k.model(),
                    k.name(),
                    &purpose(k, g.scale),
                    Task::Build(plot, k),
                    &format!("build:{i}"),
                    "Build",
                )
            }
        }
        s += "<h3>On the road</h3>";
        for (id, name, detail) in [
            ("warehouse", "Warehouse", "Stores and ships goods"),
            ("barricade", "Barricade", "+15 defense at one crossing"),
            ("trap", "Trap", "Stops one attacker"),
        ] {
            let p = crate::catalog::item(id);
            let d = &g.network.regions[g.region];
            let lock = d.check(id).err();
            write!(
                s,
                "<div class='structure'>{}<div><b>{name}</b><small>{detail}</small>{}{}</div>{}</div>",
                model(id),
                self.price_tag(
                    self.selected,
                    p.gold,
                    p.materials(),
                    d.minutes(p.minutes, true)
                ),
                lock.as_ref().map_or(String::new(), |why| format!(
                    "<small class='missing'>{why}</small>"
                )),
                action(&format!("place:{id}"), "Build", "tiny fill", lock.is_some())
            )
            .unwrap()
        }
        if self.w.places[self.selected].harbor.is_some() {
            s += "<h3>On the coast</h3>";
            s += &self.harbor_row(self.selected)
        }
        s + &self.road_list()
    }
    fn site(&self) -> String {
        let c = &self.g.camps[self.selected];
        let i = self.plot;
        let Some(b) = c.plots[i] else {
            return self.build();
        };
        let mut s = format!(
            "<div class='site-detail'>{}<h3>{} · Lv {}</h3><p>{}</p></div>",
            model(b.kind.model()),
            b.kind.name(),
            b.level,
            purpose(b.kind, self.g.scale)
        );
        if self.tab == 5 {
            s += "<p class='shortage'>You get nothing back for it.</p><div class='duo'>";
            s += &action(&format!("plot:{i}"), "Keep", "secondary", false);
            s += &button("remove", "close", "Demolish", "danger");
            return s + "</div>";
        }
        if let Some(u) = b.kind.unit() {
            s += &self.offer(
                MODELS[u],
                UNITS[u],
                &format!("Trains {}× as fast", b.level),
                Task::Train(i),
                &format!("train:{i}"),
                &format!("Train +{}", self.g.scale.batch()[u]),
            )
        }
        if let Some(u) = b.kind.specialist() {
            s += &self.specialists(u, Some(i))
        }
        if b.level < LIMIT {
            s += &self.offer(
                b.kind.model(),
                &format!("Level {}", b.level + 1),
                "",
                Task::Improve(i),
                &format!("improve:{i}"),
                "Upgrade",
            )
        }
        s += "<div class='duo'>";
        s += &action("tab:1", "Back", "secondary", false);
        if let Some(a) = c.sites[i] {
            s += &action(&format!("node:{a}"), "Show on map", "secondary", false)
        }
        s += "</div>";
        if !c.queue.iter().any(|j| j.task.site() == Some(i)) {
            s += &action("demolish", "Demolish", "textlink", false)
        }
        s
    }
}
