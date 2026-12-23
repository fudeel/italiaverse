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
        ..=-30 => "Hostile",
        -29..=-10 => "Skeptical",
        -9..=9 => "Neutral",
        10..=29 => "Receptive",
        _ => "Supportive",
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
            "<section class='relation-card political-summary'><b class='{}'>{} {v:+}</b><small>{}% happy</small></section>",
            tone(v),
            if p.owner == r {
                mood(v)
            } else {
                diplomacy::stance(v)
            },
            p.happiness
        );
        let coalition = if g.membership(r).is_some() {
            "Manage coalition"
        } else {
            "Make a coalition"
        };
        if p.owner == r {
            s += &button("open:coalitions", "branch", coalition, "primary");
            s += &button("open:government", "crown", "Government", "secondary");
            return s;
        }
        write!(s,"<div class='oprow'><b>Support for joining</b><strong>{}% / {}%</strong></div><progress class='support-meter' value='{}' max='{}'></progress>",p.support(r).min(100),g.rules.threshold,p.support(r),g.rules.threshold).unwrap();
        s += "<div class='political-actions'>";
        for (key, k) in [
            ("talk", Mission::Diplomacy),
            ("ad", Mission::Propaganda),
            ("aid", Mission::Aid),
        ] {
            let (gold, power) = k.cost(0);
            let extra = if power > 0 {
                format!(" · {power} influence")
            } else {
                String::new()
            };
            write!(s,"<button data-action='order:{key}'>{}<span><b>{}</b><small>{gold} gold{extra}</small></span><strong>+{}</strong></button>",icon(k.icon()),k.title(),g.mission_gain(i,r,k)).unwrap()
        }
        s += "</div>";
        if !g.partners(r, p.owner) {
            s += &button("open:espionage", "search", "Send spy", "secondary");
            s += &self.spy_reports()
        }
        s += "<div class='political-links'>";
        s += &button(
            &format!("peer:{}", p.owner),
            "branch",
            "Relations",
            "secondary",
        );
        s += &button(
            &format!("deal:{}", p.owner),
            "deal",
            "Make a deal",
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
                m.report.as_deref().unwrap_or("Spy en route"),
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
        s += "<p>Choose one assignment. Reports and effects last 24 campaign hours.</p><div class='spy-list'>";
        for (op, desc) in [
            (
                Recon,
                "Reveal the city army and troops at each intersection.",
            ),
            (
                Secrets,
                "Reveal hidden traps, research, tokens and industrial reserves.",
            ),
            (
                Sabotage,
                "Disable local production and fortifications for 24 hours.",
            ),
            (
                Influence,
                "Add 10 support to every propaganda mission that arrives here.",
            ),
        ] {
            let item = crate::catalog::item(op.id());
            let disabled = self.g.spy_check(i, op).err();
            let status = disabled.as_deref().unwrap_or("Send");
            let cmd = serde_json::to_string(&Command::Spy(i, op)).unwrap();
            write!(s,"<button data-action='act:{cmd}' {}><div><b>{}</b><small>{desc}</small><small>{} gold · {} influence · {}</small></div><strong>{status}</strong></button>",if disabled.is_some(){"disabled"}else{""},op.title(),item.gold,item.power,duration(item.minutes)).unwrap()
        }
        s + "</div>"
    }
    fn trade_state(&self, b: usize) -> &'static str {
        let d = &self.g.diplomacy;
        let a = self.g.region;
        if d.barred(a, b) || d.barred(b, a) {
            "Embargo"
        } else if d.block(a, b).is_some() {
            "Trade closed"
        } else if d.pact(a, b) {
            "Trade pact"
        } else {
            "Open trade"
        }
    }
    pub fn relations(&self) -> String {
        let g = &self.g;
        let a = g.region;
        let b = self.peer;
        if b == a || !g.active_region(b) {
            return self.coalition_screen(false);
        }
        let d = &g.diplomacy;
        let mut s = self.envoy(b);
        write!(
            s,
            "<div class='line'><span>Our opinion of {}</span>{}</div>",
            REGIONS[b],
            score(d.opinion[a][b])
        )
        .unwrap();
        if g.human(a) {
            s += "<div class='choose-stance'>";
            for (key, value, title) in [
                ("oppose", -30, "Oppose"),
                ("neutral", 0, "Neutral"),
                ("support", 60, "Support"),
            ] {
                write!(
                    s,
                    "<button data-action='policy:{key}' aria-pressed='{}'>{title}</button>",
                    d.opinion[a][b] == value
                )
                .unwrap();
            }
            s += "</div><small class='footnote'>You set your stance. Mutual support counts toward diplomacy. Opposing a partner ends its trade pact.</small>";
        }
        if g.human(b) {
            s += "<p class='tip'>This player chooses their own stance. Use Make a deal to agree on a trade pact before exchanging goods.</p>";
        }
        let freight = g
            .trade
            .shipments
            .iter()
            .filter(|s| s.visible(a) && s.visible(b))
            .count();
        if freight > 0 {
            write!(s,"<button class='freight-row' data-action='open:routes'>{}<span><b>Shipments in transit · {freight}</b><small>Goods and payments already on the way will arrive even under an embargo.</small></span>{}</button>",fleet::vehicle(3),icon("right")).unwrap()
        }

        s += &self.passage_ties(b);
        for (key, kind) in [("alliance", Accord::Alliance), ("borders", Accord::Access)] {
            if d.bond(a, b, kind).is_some() {
                let k = Policy::Break(kind);
                write!(s,"<button class='policy' data-action='policy:{key}'><div><b>{}</b><small>{}</small></div>{}</button>",k.title(),if kind==Accord::Alliance{"They stop defending you"}else{"Their troops and cargo stop crossing your land"},icon("right")).unwrap()
            }
        }
        write!(s, "<h3>{}</h3>", self.trade_state(b)).unwrap();
        if let Some(reason) = d.block(a, b) {
            write!(s, "<p>{reason}. </p>").unwrap()
        } else if !g.human(b) || d.pact(a, b) {
            s += &button("trade:0", "coins", "Exchange goods", "secondary")
        }
        let granted = d
            .passage
            .iter()
            .any(|p| p.owner == a && p.guest == b && p.until > g.now);
        let revoke = granted.then_some((
            "revoke",
            Policy::Revoke,
            "Close your local areas to their troops and cargo",
        ));
        let (gold, influence) = Policy::Visit.cost();
        let visit = format!(
            "Send {gold} gold and spend {influence} influence · computer opinion +20 · once per 24h"
        );
        let pact = format!(
            "{} influence · no duties, +12 gold per day each",
            Policy::Pact.cost().1
        );
        let embargo = format!(
            "{} influence · stop future dispatches and end pacts",
            Policy::Embargo.cost().1
        );
        for (key, k, description) in [
            ("visit", Policy::Visit, visit.as_str()),
            if d.pact(a, b) {
                (
                    "leave",
                    Policy::Withdraw,
                    "Lose duty-free trade and 12 gold per day",
                )
            } else {
                ("pact", Policy::Pact, pact.as_str())
            },
            if d.barred(a, b) {
                ("lift", Policy::Lift, "Remove our restriction")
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
            write!(s,"<button class='policy' data-action='policy:{key}' {}><div><b>{}</b><small>{description}</small>{}</div>{}</button>",if reason.is_some(){"disabled"}else{""},k.title(),reason.map(|msg|format!("<small class='missing'>{msg}</small>")).unwrap_or_default(),icon("right")).unwrap()
        }
        s += &button("open:diplomacy", "branch", "Active coalitions", "secondary");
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
        send(Command::ForeignPolicy(self.peer, k));
    }
    pub fn fallout(&self, b: usize) -> String {
        let effects = self.conflicts(Some(b), &[]);
        if effects.is_empty() {
            String::new()
        } else {
            format!("<div class='fallout'><b>If you attack</b>{effects}</div>")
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
                    ends.push("pact")
                }
                ends.push("trade");
                if d.passage
                    .iter()
                    .any(|p| p.owner == c && p.guest == a && g.passage_valid(&self.w, p))
                {
                    ends.push("passage")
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
                    format!(" · ends {}", ends.join(", "))
                },
                tone(v),
                d.opinion[c][a]
            )
            .unwrap()
        }
        s
    }
}
