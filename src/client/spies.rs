//! The secret service: the spies of the player, what they can do in the selected province and how
//! likely they are caught there. Everything comes from `src/espionage.rs`, so the risk on the
//! screen is the one that the host uses.
use super::{
    art::icon,
    barracks::model,
    ui::{link, pair},
    *,
};
use crate::{
    catalog::{TREE, item, known},
    espionage::{OPERATIONS, Operation, REVOLT, SUPPORT},
};
use std::fmt::Write;

fn symbol(op: Operation) -> &'static str {
    match op {
        Operation::Recon => "eye",
        Operation::Secrets => "scroll",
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
            Operation::Recon => t!("council.reveal_city_army_troops").into(),
            Operation::Secrets => t!("council.reveal_hidden_traps_research").into(),
            Operation::Sabotage => t!("council.disable_local_production_fortifications").into(),
            Operation::Influence => {
                let g = &self.g;
                let gain = g.mission_gain(self.selected, g.region, Mission::Propaganda);
                t!("council.add_10_reputation_every", gain, SUPPORT)
            }
            Operation::Revolt => t!("council.province_joins_without_war", REVOLT),
        }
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
    /// Whether spies of the player may go to the selected province at all.
    pub fn spy_target(&self) -> bool {
        let owner = self.g.provinces[self.selected].owner;
        owner != self.g.region && !self.g.partners(self.g.region, owner)
    }
    pub fn espionage_screen(&self) -> String {
        let mut s = self.service();
        if self.spy_target() {
            s += &self.spy_reports();
            s += &self.missions()
        } else {
            s += &format!("<p class='tip'>{}</p>", t!("espionage.pick_target"))
        }
        s + &self.spies_away()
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
        let mut s = String::new();
        if g.neutral(g.region).is_some() {
            s += &format!(
                "<p class='shortage'><b>{}</b></p>",
                t!("neutrality.warn_spy")
            )
        }
        s += &format!(
            "<p>{}</p><div class='spy-list'>",
            t!("council.choose_one_assignment_reports")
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
