//! Public approval is local. State visits and trade agreements affect entire governments.
use super::{
    art::{crest, icon},
    ui::button,
    *,
};
use crate::{
    diplomacy::{self, Policy},
    treaty::Accord,
};
use std::fmt::Write;

pub fn tone(v: i16) -> &'static str {
    if v >= 10 {
        "positive"
    } else if v <= -10 {
        "negative"
    } else {
        "neutral"
    }
}
pub fn mood(v: i16) -> &'static str {
    match v {
        ..=-30 => t!("stance.hostile"),
        -29..=-10 => t!("council.skeptical"),
        -9..=9 => t!("stance.neutral"),
        10..=29 => t!("council.receptive"),
        _ => t!("council.supportive"),
    }
}
pub fn score(v: i16) -> String {
    format!("<b class='rating {}'>{v:+}</b>", tone(v))
}
impl App {
    pub fn politics_panel(&self) -> String {
        let g = &self.g;
        let r = g.region;
        let i = self.selected;
        let p = &g.provinces[i];
        let v = g.approval(i, r);
        let mut s = format!(
            "<section class='relation-card political-summary'><b class='{}'>{} {v:+}</b><small>{}</small></section>",
            tone(v),
            if p.owner == r {
                mood(v)
            } else {
                diplomacy::stance(v)
            },
            t!("council.happy", p.happiness)
        );
        let coalition = if g.membership(r).is_some() {
            t!("council.manage_coalition")
        } else {
            t!("council.make_coalition")
        };
        if p.owner == r {
            s += &button("open:coalitions", "branch", coalition, "primary");
            s += &button(
                "open:government",
                "crown",
                t!("word.government"),
                "secondary",
            );
            return s;
        }
        s += &self.mood_link(
            t!("council.win_people_over"),
            &t!("council.they_join_you_at", g.rules.threshold),
            &format!("{}%", g.reputation(i, r)),
        );
        if !g.partners(r, p.owner) {
            s += &button(
                "open:espionage",
                "search",
                t!("council.send_spy"),
                "secondary",
            );
            s += &self.spy_reports()
        }
        s += "<div class='political-links'>";
        s += &button(
            &format!("peer:{}", p.owner),
            "branch",
            t!("council.relations"),
            "secondary",
        );
        s += &button(
            &format!("deal:{}", p.owner),
            "deal",
            t!("council.make_deal"),
            "secondary",
        );
        s += "</div>";
        s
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
    pub fn espionage_screen(&self) -> String {
        use crate::espionage::Operation::*;
        let i = self.selected;
        let mut s = self.spy_reports();
        s += &format!(
            "<p>{}</p><div class='spy-list'>",
            t!("council.choose_one_assignment_reports")
        );
        for (op, desc) in [
            (Recon, t!("council.reveal_city_army_troops")),
            (Secrets, t!("council.reveal_hidden_traps_research")),
            (
                Sabotage,
                t!("council.disable_local_production_fortifications"),
            ),
            (Influence, t!("council.add_10_reputation_every")),
        ] {
            let item = crate::catalog::item(op.id());
            let disabled = self.g.spy_check(i, op).err();
            let status = disabled.as_deref().unwrap_or(t!("word.send"));
            let cmd = serde_json::to_string(&Command::Spy(i, op)).unwrap();
            write!(s, "<button data-action='act:{cmd}' {}><div><b>{}</b><small>{desc}</small><small>{} · {} · {}</small></div><strong>{status}</strong></button>", if disabled.is_some(){"disabled"}else{""}, op.title(), t!("treaty.gold", item.gold), t!("treaty.influence", item.power), duration(item.minutes)).unwrap()
        }
        s + "</div>"
    }
    fn trade_state(&self, b: usize) -> &'static str {
        let d = &self.g.diplomacy;
        let a = self.g.region;
        if d.barred(a, b) || d.barred(b, a) {
            t!("council.embargo")
        } else if d.block(a, b).is_some() {
            t!("council.trade_closed")
        } else if d.pact(a, b) {
            t!("treaty.trade_pact")
        } else {
            t!("council.open_trade")
        }
    }
    pub fn relations(&self) -> String {
        let g = &self.g;
        let a = g.region;
        let b = self.peer;
        if b == a || !g.active_region(b) {
            return self.diplomacy_screen();
        }
        let d = &g.diplomacy;
        let mut s = self.envoy(b);
        write!(
            s,
            "<div class='line'><span>{}</span>{}</div>",
            t!("council.our_opinion", REGIONS[b]),
            score(d.opinion[a][b])
        )
        .unwrap();
        if g.human(a) {
            s += "<div class='choose-stance'>";
            for (key, value, title) in [
                ("oppose", -30, t!("council.oppose")),
                ("neutral", 0, t!("stance.neutral")),
                ("support", 60, t!("council.support")),
            ] {
                write!(
                    s,
                    "<button data-action='policy:{key}' aria-pressed='{}'>{title}</button>",
                    d.opinion[a][b] == value
                )
                .unwrap();
            }
            s += &format!(
                "</div><small class='footnote'>{}</small>",
                t!("council.mutual_support_helps_diplomatic")
            );
        }
        if g.human(b) {
            s += &format!(
                "<p class='tip'>{}</p>",
                t!("council.player_make_deal_trade")
            );
        }
        let freight = g
            .trade
            .shipments
            .iter()
            .filter(|s| s.visible(a) && s.visible(b))
            .count();
        if freight > 0 {
            write!(s, "<button class='freight-row' data-action='open:routes'>{}<span><b>{} · {freight}</b><small>{}</small></span>{}</button>", fleet::vehicle(3), t!("council.shipments_transit"), t!("council.they_arrive_even_under"), icon("right")).unwrap()
        }

        s += &self.passage_ties(b);
        for (key, kind) in [("alliance", Accord::Alliance), ("borders", Accord::Access)] {
            if d.bond(a, b, kind).is_some() {
                let k = Policy::Break(kind);
                write!(s, "<button class='policy' data-action='policy:{key}'><div><b>{}</b><small>{}</small></div>{}</button>", k.title(), if kind==Accord::Alliance{t!("council.they_stop_defending_you")}else{t!("council.their_troops_cargo_stop")}, icon("right")).unwrap()
            }
        }
        write!(s, "<h3>{}</h3>", self.trade_state(b)).unwrap();
        if let Some(reason) = d.block(a, b) {
            write!(s, "<p>{reason}. </p>").unwrap()
        } else if !g.human(b) || d.pact(a, b) {
            s += &button(
                "trade:0",
                "coins",
                t!("council.exchange_goods"),
                "secondary",
            )
        }
        let granted = d
            .passage
            .iter()
            .any(|p| p.owner == a && p.guest == b && p.until > g.now);
        let revoke = granted.then_some(("revoke", Policy::Revoke, t!("council.close_roads_them")));
        let (gold, influence) = Policy::Visit.cost();
        let visit = format!(
            "{} · {} · {}",
            t!("council.gold_influence", gold, influence),
            t!("council.opinion_20"),
            t!("council.once_day")
        );
        let pact = format!(
            "{} · {}",
            t!("treaty.influence", Policy::Pact.cost().1),
            t!("council.no_duties_12_gold")
        );
        let embargo = format!(
            "{} · {}",
            t!("treaty.influence", Policy::Embargo.cost().1),
            t!("council.no_more_trade_them")
        );
        for (key, k, description) in [
            ("visit", Policy::Visit, visit.as_str()),
            if d.pact(a, b) {
                (
                    "leave",
                    Policy::Withdraw,
                    t!("council.lose_duty_free_trade"),
                )
            } else {
                ("pact", Policy::Pact, pact.as_str())
            },
            if d.barred(a, b) {
                ("lift", Policy::Lift, t!("council.remove_our_restriction"))
            } else {
                ("ban", Policy::Embargo, embargo.as_str())
            },
        ]
        .into_iter()
        .chain(revoke)
        {
            if g.human(b) && matches!(k, Policy::Visit | Policy::Pact) {
                continue;
            }
            let reason = g.policy_check(b, k).err();
            write!(s, "<button class='policy' data-action='policy:{key}' {}><div><b>{}</b><small>{description}</small>{}</div>{}</button>", if reason.is_some(){"disabled"}else{""}, k.title(), reason.map(|msg|format!("<small class='missing'>{msg}</small>")).unwrap_or_default(), icon("right")).unwrap()
        }
        s += &button(
            "open:diplomacy",
            "branch",
            t!("council.all_governments"),
            "secondary",
        );
        s
    }
    pub fn policy(&mut self, key: &str) {
        let k = match key {
            "alliance" => Policy::Break(Accord::Alliance),
            "borders" => Policy::Break(Accord::Access),
            "oppose" => Policy::Stance(-30),
            "neutral" => Policy::Stance(0),
            "support" => Policy::Stance(60),
            "visit" => Policy::Visit,
            "pact" => Policy::Pact,
            "leave" => Policy::Withdraw,
            "ban" => Policy::Embargo,
            "lift" => Policy::Lift,
            "revoke" => Policy::Revoke,
            _ => return,
        };
        self.negotiating = true;
        self.agree(Command::ForeignPolicy(self.peer, k));
    }
    pub fn fallout(&self, b: usize) -> String {
        let effects = self.conflicts(Some(b), &[]);
        if effects.is_empty() {
            String::new()
        } else {
            format!(
                "<div class='fallout'><b>{}</b>{effects}</div>",
                t!("council.if_you_attack")
            )
        }
    }
    /// Governments that change their view of you when the march leaves, worst first, and the
    /// ties each change ends. The host applies the same list at dispatch.
    pub fn conflicts(&self, victim: Option<usize>, closed: &[usize]) -> String {
        let g = &self.g;
        let a = g.region;
        let d = &g.diplomacy;
        let mut list = g.provocations(&self.w, a, victim, closed);
        list.sort_by_key(|e| e.1);
        let mut s = String::new();
        for (c, v, cause) in list {
            let mut ends = vec![];
            if v <= diplomacy::CLOSED && d.block(a, c).is_none() {
                if d.pact(a, c) {
                    ends.push(t!("council.ends_pact"))
                }
                ends.push(t!("council.ends_trade"));
                if d.passage
                    .iter()
                    .any(|p| p.owner == c && p.guest == a && g.passage_valid(&self.w, p))
                {
                    ends.push(t!("council.ends_passage"))
                }
            }
            write!(
                s,
                "<div class='conflict'>{}<span><b>{}</b><small>{}{}</small></span><b class='{}'>{:+} → {v:+}</b></div>",
                crest(c),
                REGIONS[c],
                cause.label(),
                if ends.is_empty() {
                    String::new()
                } else {
                    format!(" · {}", t!("council.finisce", ends.join(", ")))
                },
                tone(v),
                d.opinion[c][a]
            )
            .unwrap()
        }
        s
    }
}
