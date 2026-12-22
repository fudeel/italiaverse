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
    pub fn opinion_card(&self) -> String {
        let g = &self.g;
        let r = g.region;
        let id = self.selected;
        let p = &g.provinces[id];
        let v = g.approval(id, r);
        let own = p.owner == r;
        let angle = v as f32 * 0.86;
        let (heading, label) = if own {
            ("Approval", mood(v))
        } else {
            ("Their stance", diplomacy::stance(v))
        };
        let mut s = format!(
            r##"<section class="relation-card"><div class="dial"><small>{heading}</small>
          <svg viewBox="0 0 124 73" aria-hidden="true">
            <g fill="none" stroke-width="9">
             <path stroke="#ec786b" d="M10 62A52 52 0 0 1 43 13.6"/>
             <path stroke="#98a4aa" d="M46 12.5A52 52 0 0 1 78 12.5"/>
             <path stroke="#54d5ae" d="M81 13.6A52 52 0 0 1 114 62"/>
            </g>
            <path d="M62 23L66 62H58Z" fill="#fff3cd" transform="rotate({angle} 62 62)"/>
            <circle cx="62" cy="62" r="6" fill="#ffdea1"/>
          </svg><b class="{}">{label} {v:+}</b></div><div class="relation-actions">"##,
            tone(v)
        );
        if own {
            s += &button("open:government", "crown", "Council", "secondary");
            s += &button("open:diplomacy", "branch", "Diplomacy", "secondary");
        } else {
            s += &button(
                &format!("peer:{}", p.owner),
                "branch",
                "Diplomacy",
                "secondary",
            );
            s += &button(
                &format!("deal:{}", p.owner),
                "deal",
                "Make a deal",
                "secondary",
            );
        }
        s += "</div></section>";
        s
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
    /// The trade state, or the strongest treaty when one is in force.
    pub fn tie_label(&self, b: usize) -> String {
        match self.tie(b) {
            7 => self.trade_state(b).into(),
            t => super::hud::TIES[t].1.into(),
        }
    }
    pub fn relations(&self) -> String {
        let g = &self.g;
        let a = g.region;
        let b = self.peer;
        if b == a || !g.active_region(b) {
            return self.diplomacy_view();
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
        for (key, k, description) in [
            (
                "visit",
                Policy::Visit,
                "Send 100 gold and spend 8 influence · computer opinion +20 · once per 24h",
            ),
            if d.pact(a, b) {
                (
                    "leave",
                    Policy::Withdraw,
                    "Lose duty-free trade and 12 gold per day",
                )
            } else {
                (
                    "pact",
                    Policy::Pact,
                    "15 influence · no duties, +12 gold per day each",
                )
            },
            if d.barred(a, b) {
                ("lift", Policy::Lift, "Remove our restriction")
            } else {
                (
                    "ban",
                    Policy::Embargo,
                    "5 influence · stop future dispatches and end pacts",
                )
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
        s += &button("open:diplomacy", "branch", "All governments", "secondary");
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
