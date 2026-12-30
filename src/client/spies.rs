//! The secret service: the spies of the player, what the one in the selected province watches and
//! sees, what else they can do there and how likely they are caught. Everything comes from
//! `src/espionage.rs`, so the risk on the screen is the one that the host uses.
use super::{
    art::{crest, icon},
    barracks::model,
    cabinet::tags,
    hud::lenses,
    ui::{button, link, pair},
    *,
};
use crate::{
    catalog::{TREE, item, known},
    diplomacy::{ENEMY, FRIEND},
    espionage::{Agent, DAILY, FOCUSES, Focus, OPERATIONS, Operation, POST, REVOLT, SUPPORT},
    politics::Modifiers,
};
use std::fmt::Write;

/// The picture of the view that is about the same thing.
fn emblem(focus: Focus) -> &'static str {
    let layer = match focus {
        Focus::Happiness => 2,
        Focus::Region => 3,
        Focus::Politics => 0,
        Focus::Economy => 1,
        Focus::Troops => TROOPS,
    };
    lenses().into_iter().find(|l| l.0 == layer).unwrap().1
}
/// The color of a risk between nothing and the worst there is.
fn alarm(risk: u32, most: u32) -> &'static str {
    match risk * 100 / most {
        ..=20 => "low",
        21..=47 => "fair",
        _ => "high",
    }
}

fn symbol(op: Operation) -> &'static str {
    match op {
        Operation::Secrets | Operation::Recon => "eye",
        Operation::Influence => "horn",
        Operation::Sabotage => "alert",
        Operation::Revolt => "flag",
    }
}
fn price(id: &str) -> String {
    let p = item(id);
    format!(
        "{} · {} · {}",
        t!("treaty.gold", p.gold),
        t!("treaty.influence", p.power),
        duration(p.minutes)
    )
}
impl App {
    /// What a mission gives in the selected province.
    fn mission_text(&self, op: Operation) -> String {
        match op {
            Operation::Secrets | Operation::Recon => String::new(),
            Operation::Sabotage => t!("council.disable_local_production_fortifications").into(),
            Operation::Influence => {
                let g = &self.g;
                let gain = g.mission_gain(self.selected, g.region, Mission::Propaganda);
                t!("council.add_10_reputation_every", gain, SUPPORT)
            }
            Operation::Revolt => t!("council.province_joins_without_war", REVOLT),
        }
    }
    /// The spy in the selected province, or the way to send one. One press on a side sends a spy
    /// to watch it, or turns the one that is there. Below stands what it sees.
    pub fn lookout(&self) -> String {
        let g = &self.g;
        let (r, i) = (g.region, self.selected);
        let agent = g.agent(r, i);
        let there = agent.filter(|a| a.since <= g.now);
        let blocked = agent.is_none().then(|| g.post_check(i).err()).flatten();
        let (title, note) = match agent {
            None => (t!("council.send_spy"), price(POST)),
            Some(a) if there.is_none() => (t!("council.spy_en_route"), duration(a.since - g.now)),
            Some(a) => {
                let risk = g.daily_risk(r, i, a.peak);
                (t!("espionage.your_spy"), t!("espionage.risk_today", risk))
            }
        };
        let mut s = String::new();
        if g.neutral(r).is_some() {
            write!(
                s,
                "<p class='shortage'><b>{}</b></p>",
                t!("neutrality.warn_spy")
            )
            .unwrap()
        }
        write!(
            s,
            "<section class='lookout'><header>{}<div><b>{title}</b><small>{note}</small></div>{}</header><small>{}</small><div class='focuses'>",
            model("spy"),
            match agent {
                Some(_) => format!(
                    "<button type='button' class='tiny' data-action='act:{}'>{}</button>",
                    serde_json::to_string(&Command::RecallSpy(i)).unwrap(),
                    t!("espionage.recall")
                ),
                None => String::new(),
            },
            t!("espionage.risk_a_day")
        )
        .unwrap();
        for focus in FOCUSES {
            let command = match agent {
                Some(_) => Command::Refocus(i, focus),
                None => Command::PostSpy(i, focus),
            };
            let risk = g.daily_risk(r, i, focus);
            write!(
                s,
                "<button type='button' data-action='act:{}' aria-pressed='{}' {}>{}<b>{}</b><strong class='{}'>{risk}%</strong></button>",
                serde_json::to_string(&command).unwrap(),
                agent.is_some_and(|a| a.focus == focus),
                if blocked.is_some() { "disabled" } else { "" },
                icon(emblem(focus)),
                focus.title(),
                alarm(risk, DAILY[1])
            )
            .unwrap()
        }
        s += "</div>";
        if let Some(why) = blocked {
            write!(s, "<p class='missing'>{why}</p>").unwrap()
        }
        if let Some(a) = there {
            write!(s, "<div class='findings'>{}</div>", self.findings(a)).unwrap()
        }
        s + "</section>"
    }
    /// What the spy in a province sees now.
    fn findings(&self, a: &Agent) -> String {
        let g = &self.g;
        let i = a.target;
        let b = g.provinces[i].owner;
        match a.focus {
            Focus::Happiness => self.mood() + &self.reasons(),
            Focus::Region => {
                let d = &g.network.regions[b];
                let mut s = pair(t!("word.research"), t!("espionage.level", d.level()));
                if let Some(t) = TREE.iter().rfind(|t| d.completed.contains(&t.id)) {
                    s += &pair(t!("espionage.last_project"), known(&t.name))
                }
                s += &pair(t!("word.tokens"), number(d.tokens));
                let nodes = g.network.nodes.iter();
                for (&a, _) in nodes.filter(|(_, n)| n.province == i && n.trap) {
                    s += &pair(t!("site.trap"), &self.w.areas[a].name)
                }
                s + &self.estate(i)
            }
            Focus::Politics => {
                let given = tags(&Modifiers::default(), &g.mods(b));
                let mut s = pair(t!("word.government"), g.government(b).form.title());
                let power = number(g.regions[b].power);
                let daily = t!("hud.day", format_args!("{:+}", g.influence_income(b)));
                s += &pair(t!("word.influence"), format_args!("{power} · {daily}"));
                if !given.is_empty() {
                    write!(s, "<div class='effects'>{given}</div>").unwrap()
                }
                // What the government thinks of the others.
                let others = |c: &usize| *c != b && g.active_region(*c);
                let opinion = &g.diplomacy.opinion[b];
                for (label, friendly) in
                    [(t!("stance.friendly"), true), (t!("stance.hostile"), false)]
                {
                    let mut names: Vec<usize> = (0..REGIONS.len())
                        .filter(others)
                        .filter(|&c| {
                            if friendly {
                                opinion[c] >= FRIEND
                            } else {
                                opinion[c] <= ENEMY
                            }
                        })
                        .collect();
                    names.sort_by_key(|&c| std::cmp::Reverse(opinion[c].abs()));
                    let names: Vec<_> = names.into_iter().take(3).map(|c| REGIONS[c]).collect();
                    if !names.is_empty() {
                        s += &pair(label, names.join(", "))
                    }
                }
                // Who tries to win this province over, and how far the player is.
                let mut rivals: Vec<usize> = (0..REGIONS.len())
                    .filter(others)
                    .filter(|&c| c == g.region || g.provinces[i].influence[c] > 0)
                    .collect();
                rivals.sort_by_key(|&c| std::cmp::Reverse(g.reputation(i, c)));
                write!(s, "<h3>{}</h3>", t!("espionage.people_prefer")).unwrap();
                for c in rivals.into_iter().take(3) {
                    write!(
                        s,
                        "<div class='datum'><span>{}{}</span><b>{}%</b></div>",
                        crest(c),
                        REGIONS[c],
                        g.reputation(i, c)
                    )
                    .unwrap()
                }
                s
            }
            Focus::Economy => self.spied_books(b),
            Focus::Troops => {
                let roll = |place: &str, army: Army| {
                    let men = t!("barracks.troops", number(count(army) as i64));
                    pair(place, men) + &self.roll(army, b)
                };
                let c = &g.camps[i];
                let mut s = roll(self.w.places[i].city(), c.army);
                for (&a, n) in g.network.nodes.iter() {
                    if n.province == i && n.occupier.unwrap_or(b) == b && count(n.army) > 0 {
                        s += &roll(&self.w.areas[a].name, n.army)
                    }
                }
                for j in c.queue.iter().filter(|j| !j.task.construction()) {
                    let left = t!("time.left", duration(j.left));
                    s += &pair(&j.task.label(c, g.scale), left)
                }
                s
            }
        }
    }
    /// Profit and loss of another region: its gold first, then what it gains of every good.
    fn spied_books(&self, b: usize) -> String {
        let g = &self.g;
        let mut s = String::from("<div class='books'>");
        let mut row = |symbol: &str, name: &str, net: i64, held: i64| {
            let (class, arrow) = warehouse::trend(net);
            write!(
                s,
                "<div title='{name}'>{}<b class='{class}'>{}<i>{arrow}</i></b><small>{}</small></div>",
                icon(symbol),
                balance::signed(net),
                number(held)
            )
            .unwrap()
        };
        row("coins", t!("word.gold"), g.income(b), g.regions[b].gold);
        for (k, symbol) in art::GOOD_ICONS.iter().enumerate() {
            let (made, used) = g.balance(&self.w, b, k);
            let held = if k < 3 {
                let own = (0..g.camps.len()).filter(|&i| g.provinces[i].owner == b);
                own.map(|i| g.camps[i].stores[k] / 5).sum()
            } else {
                g.network.regions[b].reserve[k]
            };
            row(symbol, good(k), made - used, held)
        }
        s + "</div>"
    }
    pub fn spy_reports(&self) -> String {
        let mut s = String::new();
        for m in self
            .g
            .network
            .spies
            .iter()
            .filter(|m| m.region == self.g.region && m.target == self.selected)
        {
            write!(
                s,
                "<div class='spy-report'><b>{}</b><small>{} · {}</small></div>",
                m.op.title(),
                m.report.as_deref().unwrap_or(t!("council.spy_en_route")),
                duration(m.end - self.g.now)
            )
            .unwrap()
        }
        s
    }
    /// Whether the player may read what the region of a province makes, uses, earns and spends.
    pub fn reads(&self, i: usize) -> bool {
        self.g.books_open(self.g.region, self.g.provinces[i].owner)
    }
    /// Whether the player may know what a government has in its treasury.
    pub fn funds(&self, b: usize) -> bool {
        self.g.books_open(self.g.region, b)
    }
    /// Whether the player may know how the people of a province feel.
    pub fn feels(&self, i: usize) -> bool {
        self.g.knows_mood(self.g.region, i)
    }
    /// In place of something that only a spy can tell.
    pub fn spy_lock(&self) -> String {
        button(
            "open:espionage",
            "lock",
            t!("council.send_spy"),
            "secondary",
        )
    }
    /// Whether spies of the player may go to the selected province at all.
    pub fn spy_target(&self) -> bool {
        let owner = self.g.provinces[self.selected].owner;
        owner != self.g.region && !self.g.partners(self.g.region, owner)
    }
    pub fn espionage_screen(&self) -> String {
        let mut s = self.service();
        if self.spy_target() {
            s += &self.lookout();
            s += &self.spy_reports();
            s += &self.missions()
        } else {
            s += &format!("<p class='tip'>{}</p>", t!("espionage.pick_target"))
        }
        s + &self.stations() + &self.spies_away()
    }
    /// Every spy that stays in a province. A press opens that province here.
    fn stations(&self) -> String {
        let g = &self.g;
        let mut s = String::new();
        for a in g.network.agents.iter().filter(|a| a.region == g.region) {
            if s.is_empty() {
                write!(s, "<h3>{}</h3>", t!("espionage.your_spies")).unwrap()
            }
            let on_way = a.since > g.now;
            s += &link(
                &format!("quick:spy:{}", a.target),
                emblem(a.focus),
                self.w.places[a.target].city(),
                &if on_way {
                    format!("{} · {}", a.focus.title(), duration(a.since - g.now))
                } else {
                    a.focus.title().into()
                },
                &format!("{}%", g.daily_risk(g.region, a.target, a.peak)),
            )
        }
        s
    }
    /// The spies at home, the next ones and the watch on the spies of others.
    fn service(&self) -> String {
        let g = &self.g;
        let r = g.region;
        let d = &g.network.regions[r];
        let mut counts = t!("espionage.trained", d.spies, g.spy_limit(r));
        if let Some(end) = d.recruits.iter().min() {
            counts += &format!(" · {}", t!("espionage.next_ready", duration(end - g.now)))
        }
        let blocked = g.recruit_check().err();
        let mut s = format!(
            "<section class='spy-service'>{}<div><b>{}</b><small>{counts}</small></div><button type='button' class='primary' data-action='act:{}' {}>{}<small>{}</small></button></section>",
            model("spy"),
            t!("espionage.free", g.free_spies(r)),
            serde_json::to_string(&Command::TrainSpy).unwrap(),
            if blocked.is_some() { "disabled" } else { "" },
            t!("espionage.train"),
            price("spy")
        );
        if let Some(why) = blocked {
            write!(s, "<p class='missing'>{why}</p>").unwrap()
        }
        s += &pair(t!("espionage.your_watch"), format_args!("+{}%", g.watch(r)));
        // The first project of the branch that is still missing, on each side.
        let next = TREE
            .iter()
            .find(|t| t.branch == "Espionage" && !d.completed.contains(&t.id));
        if let Some(t) = next {
            s += &link(
                &format!("study:{}", t.id),
                "star",
                t!("word.research"),
                known(&t.name),
                "",
            )
        }
        s
    }
    fn missions(&self) -> String {
        let g = &self.g;
        let i = self.selected;
        let mut s = format!(
            "<h3>{}</h3><div class='spy-list'>",
            t!("espionage.missions")
        );
        for op in OPERATIONS {
            // A mission that waits for a project leads to it.
            let project = TREE.iter().find(|t| {
                t.unlocks.iter().any(|id| id == op.id())
                    && !g.network.regions[g.region].completed.contains(&t.id)
            });
            let blocked = g.spy_check(i, op).err();
            let action = match project {
                Some(t) => format!("study:{}", t.id),
                None => format!(
                    "act:{}",
                    serde_json::to_string(&Command::Spy(i, op)).unwrap()
                ),
            };
            let risk = g.spy_risk(g.region, i, op);
            write!(
                s,
                "<button type='button' data-action='{action}' {}>{}<div><b>{}</b><small>{}</small><small>{}</small>{}</div><strong class='{}'>{risk}%<small>{}</small></strong></button>",
                if blocked.is_some() && project.is_none() {
                    "disabled"
                } else {
                    ""
                },
                icon(if project.is_some() { "lock" } else { symbol(op) }),
                op.title(),
                self.mission_text(op),
                price(op.id()),
                blocked
                    .map(|why| format!("<small class='missing'>{why}</small>"))
                    .unwrap_or_default(),
                match risk {
                    ..=20 => "low",
                    21..=45 => "fair",
                    _ => "high",
                },
                t!("espionage.risk")
            )
            .unwrap()
        }
        s += &format!(
            "</div><p class='footnote'>{}</p>",
            t!("espionage.if_caught")
        );
        s
    }
    /// Spies that are still out, in any province.
    fn spies_away(&self) -> String {
        let g = &self.g;
        let mut s = String::new();
        let away = g.network.spies.iter();
        for m in away.filter(|m| m.region == g.region && m.report.is_none()) {
            if s.is_empty() {
                write!(s, "<h3>{}</h3>", t!("dialogs.under_way")).unwrap()
            }
            s += &link(
                &format!("spy-go:{}", m.target),
                symbol(m.op),
                m.op.title(),
                &format!(
                    "{} · {}",
                    self.w.places[m.target].city(),
                    duration(m.end - g.now)
                ),
                &format!("{}%", g.spy_risk(g.region, m.target, m.op)),
            )
        }
        s
    }
}
