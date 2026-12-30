//! Public approval is local. State visits and trade agreements affect entire governments. The
//! Political view also wins over the people of a foreign province.
use super::{
    art::{crest, icon},
    happiness::Deed,
    ui::button,
    *,
};
use crate::{
    diplomacy::{self, Policy},
    reputation::{resistance_pct, siege_pct},
    sight::{SHOWS_BUILDINGS, SHOWS_TROOPS},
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
/// "12% faster", "8% slower" or nothing at 100%.
fn shift(pct: i64, more: &str, less: &str) -> Option<String> {
    match pct - 100 {
        0 => None,
        d if d > 0 => Some(format!("{d}% {more}")),
        d => Some(format!("{}% {less}", -d)),
    }
}

impl App {
    pub fn politics_panel(&self) -> String {
        let g = &self.g;
        let r = g.region;
        let i = self.selected;
        let p = &g.provinces[i];
        let v = g.approval(i, r);
        let mut s = format!(
            "<section class='relation-card political-summary'><b class='{}'>{} {v:+}</b></section>",
            tone(v),
            if p.owner == r {
                mood(v)
            } else {
                diplomacy::stance(v)
            }
        );
        let coalition = if g.membership(r).is_some() {
            t!("council.manage_coalition")
        } else {
            t!("council.make_coalition")
        };
        s += "<div class='political-links'>";
        if p.owner == r {
            s += &button("open:coalitions", "branch", coalition, "secondary");
            s += &button(
                "open:government",
                "crown",
                t!("word.government"),
                "secondary",
            );
            return s + "</div>" + &self.homeland();
        }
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
        s + "</div>" + &self.gate_line() + &self.courtship()
    }
    /// What the people of a foreign province think of the player, and how to change it.
    fn courtship(&self) -> String {
        let g = &self.g;
        let (i, r) = (self.selected, g.region);
        let owner = g.provinces[i].owner;
        let value = g.reputation(i, r);
        let joins = g.rules.threshold;
        let mut steps = vec![
            (
                SHOWS_BUILDINGS + 1,
                t!("happiness.shows_you_its_buildings"),
                "eye",
            ),
            (SHOWS_TROOPS, t!("happiness.shows_you_its_troops"), "swords"),
        ];
        steps.retain(|s| s.0 < joins);
        steps.push((joins, t!("happiness.joins_you_without_war"), "flag"));
        let mut s = format!(
            "<h3>{}</h3><section class='esteem'><div class='line'><b>{}</b><strong>{value}%</strong></div><div class='ladder'><i style='width:{value}%'></i>",
            t!("happiness.reputation_here"),
            match value {
                0..15 => t!("happiness.they_distrust_you"),
                15..40 => t!("happiness.they_barely_know_you"),
                40..70 => t!("happiness.they_like_you"),
                _ => t!("happiness.they_love_you"),
            }
        );
        for (at, ..) in &steps {
            write!(s, "<u style='left:{at}%'></u>").unwrap()
        }
        s += "</div><div class='steps'>";
        for (at, what, symbol) in &steps {
            write!(
                s,
                "<span class='{}'>{}<b>{at}%</b> {what}</span>",
                if value >= *at { "reached" } else { "" },
                icon(symbol)
            )
            .unwrap()
        }
        s += "</div>";
        // The same percentages the battle and the siege use.
        let effects: Vec<String> = [
            shift(
                siege_pct(value),
                t!("happiness.slower_conquer"),
                t!("happiness.faster_conquer"),
            ),
            shift(
                resistance_pct(value),
                t!("happiness.stronger_defense"),
                t!("happiness.weaker_defense"),
            ),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !effects.is_empty() {
            write!(
                s,
                "<small>{}</small>",
                t!("happiness.now", effects.join(" · "))
            )
            .unwrap()
        }
        s += &format!(
            "</section><h3>{}</h3><div class='deeds'>",
            t!("happiness.win_them_over")
        );
        for (key, k) in [
            ("talk", Mission::Diplomacy),
            ("ad", Mission::Propaganda),
            ("aid", Mission::Aid),
        ] {
            let (gold, power) = k.cost(0);
            let purse = &g.regions[r];
            s += &Deed {
                action: format!("order:{key}"),
                icon: k.icon(),
                title: k.title(),
                effect: format!(
                    "{}{}",
                    t!("treaty.gold", gold),
                    if power > 0 {
                        format!(" · {}", t!("treaty.influence", power))
                    } else {
                        String::new()
                    }
                ),
                cost: format!("+{}%", g.mission_gain(i, r, k)),
                blocked: (purse.gold < gold || purse.power < power)
                    .then(|| t!("happiness.not_enough_gold_or").into()),
            }
            .draw()
        }
        s += "</div>";
        let heard = g.propaganda_pct(i);
        if heard < 100 {
            write!(
                s,
                "<p class='tip'>{}</p>",
                if g.is_capital(i) {
                    t!("happiness.their_capital", 100 - heard)
                } else {
                    t!("happiness.shelter", 100 - heard)
                }
            )
            .unwrap()
        }
        if !g.partners(r, owner) {
            s += &self.lookout();
            s += &self.spy_reports();
            s += &button(
                "open:espionage",
                "eye",
                t!("espionage.missions"),
                "secondary",
            )
        }
        s + &button(
            "open:peace",
            "flag",
            t!("dialogs.who_likes_you_most"),
            "secondary",
        )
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
        } else if self.g.human(b) {
            t!("council.open_trade")
        } else {
            t!("word.trade")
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
                t!("council.player_sells_on_market")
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
        } else if g.human(b) {
            s += &button(
                &format!("barter:{b}"),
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
            t!("council.pact_gold")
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
                    t!("council.lose_pact_gold"),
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
