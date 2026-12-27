//! The province panel: what stands there in the Region view, the army and its buildings in the
//! Troops view, and the workers in the Economy view.
use super::{art::icon, ui::button, *};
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
fn hint(u: usize) -> &'static str {
    [
        t!("barracks.foot_can_take_cities"),
        t!("barracks.vehicle_beats_troops_foot"),
        t!("barracks.vehicle_beats_fortifications"),
        t!("barracks.foot_at_their_best"),
        t!("barracks.vehicle_fast_strong_rain"),
    ][u]
}
pub fn purpose(kind: Kind, scale: Scale) -> String {
    match kind.unit() {
        Some(i) => match kind.specialist() {
            Some(j) => t!(
                "barracks.trains",
                t!("word.lower", unit(i)),
                t!("word.lower", unit(j))
            ),
            None => t!("barracks.trains_2", t!("word.lower", unit(i))),
        },
        None => t!("barracks.defense_level", kind.bonus(scale)),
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
            notice(t!("capital.select_province_you_control"));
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
                    notice(t!("barracks.select_building_clear_plot"))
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
    /// Sites, training details, rally points and the weather belong to the tab that opened them.
    fn desk(&self) -> usize {
        match self.tab {
            _ if self.layer == 1 => 2,
            4 | 5 => 1,
            0 | 6 | 7 => 3,
            n => n,
        }
    }
    /// The tabs of the Troops view. The Region view only builds.
    pub fn army_tabs(&self) -> String {
        if self.layer != TROOPS {
            return String::new();
        }
        let c = &self.g.camps[self.selected];
        let mut s = String::from("<div class='camptabs'>");
        for (i, k) in [
            (3, t!("research.branch_army")),
            (1, t!("barracks.war_buildings")),
        ] {
            let busy = c.queue.iter().any(|j| desk(j.task) == i);
            s += &action(
                &format!("tab:{i}"),
                &format!("{k}{}", if busy { "<i class='dot'></i>" } else { "" }),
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
            4 | 5 => self.site(),
            6 => self.rally_points(),
            7 => self.elements(self.selected),
            _ => self.build(),
        };
        format!("<div class='tabbody'>{queue}{body}</div>")
    }
    /// The Workers tab of the Economy view.
    pub fn labor(&self) -> String {
        format!(
            "<div class='tabbody'>{}{}</div>",
            self.queue(),
            self.workers()
        )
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
                    &format!("{} · {price} {}", t!("word.finish"), icon("token")),
                    "tiny",
                    g.network.regions[g.region].tokens < price,
                )
            }
            let refund = if j.task.construction() {
                t!("barracks.cancel_half_materials_back")
            } else {
                t!("barracks.cancel_refund")
            };
            ops += &button(&format!("cancel:{}", j.id), "close", refund, "only");
            write!(s, r#"<div class="job"><div><b>{label}</b><small>{}</small><div class="track"><i style="width:{}%"></i></div></div>{ops}</div>"#, if active { duration(c.eta(i)) } else { t!("barracks.waiting", duration(c.eta(i))) }, 100-j.left*100/j.total).unwrap()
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
                "<div class='line selection'><b>{}</b>{}<b>{}</b>{}{}</div>",
                t!("barracks.send", t!("word.lower", job(r))),
                action("fewer", "−", "tiny", self.qty <= 1),
                self.qty,
                action("more", "+", "tiny", self.qty >= c.group(r)),
                button("clear", "close", t!("barracks.keep_them_here"), "only")
            )
            .unwrap();
            for i in (0..g.camps.len()).filter(|&i| i != id && g.owns(i)) {
                write!(s, "<button class='row' data-action='pick:{i}'><div><b>{}</b><small>{}</small></div><strong>{}</strong>{}</button>", self.w.places[i].city(), t!("barracks.room", g.worker_room(i)), duration(g.rules.travel(Mission::Transfer,&self.w,id,i)), icon("right")).unwrap()
            }
            return s;
        }
        write!(
            s,
            "<div class='line'><b>{}</b><span>{}</span></div>",
            t!("count.workers", c.workers),
            match c.idle() {
                0 => t!("barracks.all_at_work").into(),
                n => t!("barracks.idle", n),
            }
        )
        .unwrap();
        for r in [0, 4, 1, 2, 3] {
            let n = c.group(r);
            let gain = match r {
                0 => t!("barracks.food_hour", 12 * n),
                1 => t!("barracks.wood_hour", 12 * n),
                2 => t!("barracks.stone_hour", 12 * n),
                3 => t!("barracks.builds_as_fast", n),
                _ => format!(
                    "{} · {}",
                    t!("barracks.food_hour", 24 * n),
                    t!("barracks.up_3")
                ),
            };
            write!(
                s,
                "<div class='labor'>{}<div><b>{}</b><small>{gain}</small></div>{}<strong>{n}</strong>{}</div>",
                model(PEOPLE[r]),
                job(r),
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
            t!("barracks.worker"),
            t!("barracks.one_more_pair_hands"),
            Task::Hire,
            "hire",
            t!("barracks.hire_worker"),
        );
        if c.idle() > 0 && (0..g.camps.len()).any(|i| i != id && g.owns(i)) {
            s += &button(
                &format!("group:{IDLE}"),
                "right",
                t!("barracks.send_idle_workers_another"),
                "secondary",
            )
        }
        for p in g.parties.iter().filter(|p| p.region == g.region) {
            if p.from != id && p.to != id {
                continue;
            }
            write!(
                s,
                "<div class='line'><b>{}</b><span>{}</span>{}</div>",
                t!("barracks.way", p.amount, self.w.places[p.to].city()),
                duration(p.end - g.now),
                region::action(
                    Command::Recall {
                        from: p.from,
                        to: p.to,
                        end: p.end
                    },
                    t!("barracks.turn_back")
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
        coin("coins", t!("word.gold"), gold, g.regions[r].gold);
        for (k, n) in goods.into_iter().enumerate() {
            coin(art::GOOD_ICONS[k], good(k), n, g.available_stock(r, i, k))
        }
        if minutes > 0 {
            write!(
                s,
                "<span title='{}'>{}{}</span>",
                t!("barracks.time"),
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
        let title = units(g.camps[self.selected].army[u], u);
        match slot {
            Some(i) => self.offer(
                MODELS[u],
                &title,
                hint(u),
                Task::Special(i),
                &format!("special:{i}"),
                &t!("barracks.train", g.scale.batch()[u]),
            ),
            None => format!(
                "<div class='structure'>{}<div><b>{title}</b><small>{}</small></div></div>",
                model(MODELS[u]),
                hint(u)
            ),
        }
    }
    fn rally_points(&self) -> String {
        let from = self.selected;
        let home = &self.w.places[from];
        let rally = self.g.camps[from].rally.unwrap_or(from);
        let mut s = String::from(&format!(
            "<div class='line'><b>{}</b></div>",
            t!("barracks.new_troops_go")
        ));
        let travel = Travel::Troops {
            region: self.g.region,
            target: None,
        };
        for to in
            std::iter::once(from).chain(home.neighbors.iter().copied().filter(|&n| self.g.owns(n)))
        {
            let label = self.w.places[to].city();
            let note = if to == from {
                t!("barracks.stay_camp").into()
            } else {
                match self.g.passable(&self.w, from, to, travel) {
                    Ok(trip) => {
                        let one = crate::camp::infantry(1);
                        duration(self.g.journey(&self.w, self.g.region, &trip, one, 0.))
                    }
                    Err(_) => t!("barracks.no_passage").into(),
                }
            };
            let selected = to == rally;
            let tail = if selected {
                t!("barracks.selected")
            } else {
                t!("barracks.choose")
            };
            write!(s, r#"<button class="row" data-action="rally:{to}" aria-pressed="{selected}">{}<div><b>{label}</b><small>{note}</small></div><strong>{tail}</strong></button>"#, icon(if selected{"flag"}else{"shield"})).unwrap();
        }
        if !home.neighbors.iter().any(|&n| self.g.owns(n)) {
            s += &format!(
                "<p class='tip'>{}</p>",
                t!("barracks.needs_neighboring_province_yours")
            );
        }
        s += &button("tab:3", "swords", t!("word.back"), "secondary");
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
                .any(|(&a, n)| count(n.army) > 0 && g.military_owner(&self.w, a) == g.region)
            || !g.lodgings(&self.w, g.region).is_empty();
        let mut s = format!(
            "<div class='line'><b>{}</b><span>{}</span></div><div class='duo'>{}{}</div>",
            t!("barracks.troops", number(men as i64)),
            t!(
                "barracks.defense",
                number(g.defense_at(id, Army::default()) as i64)
            ),
            action(
                &format!("soldiers:{id}"),
                &format!("{}{}", icon("swords"), t!("barracks.move_army")),
                "primary",
                men == 0
            ),
            action(
                &format!("gather:{id}"),
                &format!("{}{}", icon("flag"), t!("barracks.call_all_here")),
                "secondary",
                !elsewhere
            )
        );
        for u in 0..3 {
            let kind = KINDS[u];
            let level = g.levels[g.region][u];
            let title = format!(
                "{} {} <em>{}</em>",
                c.army[u],
                unit(u),
                t!("camp.grade", level)
            );
            if let Some(i) = c.slot(kind) {
                s += &self.offer(
                    MODELS[u],
                    &title,
                    hint(u),
                    Task::Train(i),
                    &format!("train:{i}"),
                    &t!("barracks.train", g.scale.batch()[u]),
                );
                if level < LIMIT {
                    let t = Task::Research(i);
                    let err = g.plan(id, t).err();
                    write!(
                        s,
                        "<div class='offer'><small title='{}'>{} {}</small>{}</div>",
                        err.clone().unwrap_or_default(),
                        t!("barracks.25_strength_everywhere"),
                        self.quote_label(id, t),
                        action(
                            &format!("tech:{i}:{level}"),
                            &t!("barracks.upgrade_lv", level + 1),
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
                        t!("barracks.under_construction", kind.name())
                    } else {
                        t!("barracks.needs", kind.name().to_lowercase())
                    },
                    action(
                        &format!("build:{u}"),
                        t!("barracks.build_2"),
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
                "<div class='line'><b>{}</b><span>{}</span>{}</div>",
                t!("barracks.posted", count(p.army)),
                t!("barracks.cover", c.cover(g.scale)),
                action("regroup", t!("barracks.regroup"), "tiny", false)
            )
            .unwrap()
        }
        write!(
            s,
            "<button class='rally-point' data-action='tab:6'>{}<span>{}</span><b>{}</b>{}</button>",
            icon("flag"),
            t!("barracks.new_troops_go"),
            self.w.places[c.rally.unwrap_or(id)].city(),
            icon("right")
        )
        .unwrap();
        let sky = g.weather(id, g.now);
        write!(
            s,
            "<button class='rally-point' data-action='tab:7'>{}<span>{}</span><b>{}</b>{}</button>",
            icon(super::sky::ICONS[sky as usize]),
            t!("sky.troops_and_weather"),
            sky.name(),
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
            "<div class='line'><b>{}</b><span>{}</span></div>",
            t!("barracks.buildings"),
            t!("barracks.plots_free", free, PLOTS)
        );
        for (i, b) in c.plots.iter().enumerate() {
            let Some(b) = b else { continue };
            let title = format!(
                "<button class='name' data-action='plot:{i}'>{} <em>{}</em></button>",
                b.kind.name(),
                t!("camp.grade", b.level)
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
                    t!("barracks.upgrade"),
                )
            } else {
                write!(s, "<div class='structure'>{}<div><b>{title}</b><small>{detail} · {}</small></div></div>", model(key), t!("barracks.highest_level")).unwrap()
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
                    t!("barracks.build"),
                )
            }
        }
        if self.layer != TROOPS {
            s += &self.depot_row()
        }
        s += &format!("<h3>{}</h3>", t!("barracks.road"));
        for (id, name, detail) in [
            (
                "barricade",
                t!("site.barricade"),
                t!("barracks.15_defense_at_one"),
            ),
            ("trap", t!("site.trap"), t!("barracks.stops_one_attacker")),
        ] {
            let p = crate::catalog::item(id);
            let d = &g.network.regions[g.region];
            let lock = d.check(id).err();
            write!(s, "<div class='structure'>{}<div><b>{name}</b><small>{detail}</small>{}{}</div>{}</div>", model(id), self.price_tag(
                    self.selected,
                    p.gold,
                    p.materials(),
                    d.minutes(p.minutes, true)
                ), lock.as_ref().map_or(String::new(), |why| format!(
                    "<small class='missing'>{why}</small>"
                )), action(&format!("place:{id}"), t!("barracks.build"), "tiny fill", lock.is_some()))
            .unwrap()
        }
        if self.w.places[self.selected].harbor.is_some() {
            s += &format!("<h3>{}</h3>", t!("barracks.coast"));
            s += &self.harbor_row(self.selected)
        }
        if self.layer == TROOPS {
            return s;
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
            "<div class='site-detail'>{}<h3>{} · {}</h3><p>{}</p></div>",
            model(b.kind.model()),
            b.kind.name(),
            t!("camp.grade", b.level),
            purpose(b.kind, self.g.scale)
        );
        if self.tab == 5 {
            s += &format!(
                "<p class='shortage'>{}</p><div class='duo'>",
                t!("barracks.you_get_nothing_back")
            );
            s += &action(
                &format!("plot:{i}"),
                t!("barracks.keep"),
                "secondary",
                false,
            );
            s += &button("remove", "close", t!("barracks.demolish"), "danger");
            return s + "</div>";
        }
        if let Some(u) = b.kind.unit().filter(|_| self.layer == TROOPS) {
            s += &self.offer(
                MODELS[u],
                unit(u),
                &t!("barracks.trains_as_fast", b.level),
                Task::Train(i),
                &format!("train:{i}"),
                &t!("barracks.train", self.g.scale.batch()[u]),
            )
        }
        if let Some(u) = b.kind.specialist().filter(|_| self.layer == TROOPS) {
            s += &self.specialists(u, Some(i))
        }
        if b.level < LIMIT {
            s += &self.offer(
                b.kind.model(),
                &t!("barracks.level", b.level + 1),
                "",
                Task::Improve(i),
                &format!("improve:{i}"),
                t!("barracks.upgrade"),
            )
        }
        s += "<div class='duo'>";
        s += &action("tab:1", t!("word.back"), "secondary", false);
        if let Some(a) = c.sites[i] {
            s += &action(
                &format!("node:{a}"),
                t!("barracks.show_map"),
                "secondary",
                false,
            )
        }
        s += "</div>";
        if !c.queue.iter().any(|j| j.task.site() == Some(i)) {
            s += &action("demolish", t!("barracks.demolish"), "textlink", false)
        }
        s
    }
}
