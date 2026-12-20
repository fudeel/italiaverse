//! Public approval is local. State visits and trade agreements affect entire governments.
use super::{
    art::{crest, icon},
    ui::button,
    *,
};
use crate::diplomacy::{self, ENEMY, FRIEND, Policy};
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
        -9..=9 => "Undecided",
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
        let (government, local) = g.sentiment(id, r);
        let v = g.approval(id, r);
        let why = if p.owner == r {
            format!(
                "Happiness {:+} · jobs &amp; wealth {:+} · tax {:+}",
                p.happiness as i16 - 50,
                (p.jobs as i16 + p.wealth as i16 - 120) / 3,
                25 - p.taxes as i16
            )
        } else {
            format!("Government {government:+} · local sentiment {local:+}")
        };
        let mut s = format!(
            "<div class='opinion'><div class='line'><div><small>Opinion of {}</small><b>{}</b></div>{}</div><div class='spectrum'><i style='left:{}%'></i></div><small>{why}</small></div>",
            REGIONS[r],
            mood(v),
            score(v),
            (v + 100) as f32 / 2.
        );
        if p.owner != r {
            write!(s,"<button class='diplomat' data-action='open:relations'>{}<span><b>{}</b><small>{} · {}</small></span>{}{}</button>",crest(p.owner),REGIONS[p.owner],diplomacy::stance(government),self.trade_state(p.owner),score(government),icon("right")).unwrap();
        }
        s += "<div class='duo'>";
        s += &button("open:governments", "branch", "Relations", "secondary");
        if g.owns(id) {
            s += &button("open:peace", "scroll", "Missions", "secondary")
        } else {
            s += &button("open:relations", "flag", "Negotiate", "secondary")
        }
        s += "</div>";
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
    pub fn governments(&self) -> String {
        let a = self.g.region;
        let d = &self.g.diplomacy;
        let mut ids: Vec<_> = (0..20)
            .filter(|&b| b != a && self.g.active_region(b))
            .collect();
        ids.sort_by_key(|&b| -d.opinion[b][a]);
        let mut s = format!(
            "<p>Governments ranked by their opinion of <b>{}</b>. Choose a region to negotiate or inspect their friends and rivals.</p>",
            REGIONS[a]
        );
        if ids.is_empty() {
            s += "<p>No other governments remain.</p>"
        }
        for b in ids {
            let seat = self.w.id(CAPITALS[b]);
            let target = if self.g.provinces[seat].owner == b {
                seat
            } else {
                self.g.provinces.iter().position(|p| p.owner == b).unwrap()
            };
            let v = d.opinion[b][a];
            write!(s,"<button class='diplomat' data-action='council:{target}'>{}<span><b>{}</b><small>{} · {}</small></span>{}{}</button>",crest(b),REGIONS[b],diplomacy::stance(v),self.trade_state(b),score(v),icon("right")).unwrap()
        }
        s
    }
    pub fn relations(&self) -> String {
        let g = &self.g;
        let a = g.region;
        let b = g.provinces[self.selected].owner;
        if b == a {
            return self.governments();
        }
        let d = &g.diplomacy;
        let v = d.opinion[b][a];
        let mut s = format!(
            "<div class='diplomat'>{}<span><b>{}</b><small>{} toward {}</small></span>{}</div><div class='line'><span>Our opinion of {}</span>{}</div>",
            crest(b),
            REGIONS[b],
            diplomacy::stance(v),
            REGIONS[a],
            score(v),
            REGIONS[b],
            score(d.opinion[a][b])
        );
        for (label, friends) in [("Friends", true), ("Rivals", false)] {
            let names: Vec<_> = (0..20)
                .filter(|&c| {
                    c != b
                        && g.active_region(c)
                        && if friends {
                            d.opinion[c][b] >= FRIEND || d.pact(c, b)
                        } else {
                            d.opinion[c][b] <= ENEMY
                        }
                })
                .map(|c| if c == a { "You" } else { REGIONS[c] })
                .collect();
            write!(
                s,
                "<div class='network'><b>{label}</b> {}</div>",
                if names.is_empty() {
                    "None".into()
                } else {
                    names.join(", ")
                }
            )
            .unwrap()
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
        s += &self.fallout(b);
        s += &self.passage_ties(b);
        write!(s, "<h3>{}</h3>", self.trade_state(b)).unwrap();
        if let Some(reason) = d.block(a, b) {
            write!(s, "<p>{reason}. A state visit can improve relations.</p>").unwrap()
        } else {
            s += &button("trade:0", "coins", "Exchange goods", "secondary")
        }
        let granted = d
            .passage
            .iter()
            .any(|p| p.owner == a && p.guest == b && p.until > g.now);
        let revoke = granted.then_some((
            "revoke",
            Policy::Revoke,
            "Close your local areas to their troops and cargo · their opinion −10",
        ));
        for (key, k, description) in [
            (
                "visit",
                Policy::Visit,
                "Send 100 gold and spend 8 influence · their opinion +20, ours +10 · once per 24h",
            ),
            if d.pact(a, b) {
                (
                    "leave",
                    Policy::Withdraw,
                    "Lose duty-free trade and 12 gold per day · their opinion −15",
                )
            } else {
                (
                    "pact",
                    Policy::Pact,
                    "15 influence · no duties, +12 gold per day each and +5 mutual opinion",
                )
            },
            if d.barred(a, b) {
                (
                    "lift",
                    Policy::Lift,
                    "Remove our restriction · their opinion +5",
                )
            } else {
                (
                    "ban",
                    Policy::Embargo,
                    "5 influence · stop future dispatches and end pacts · their opinion −20",
                )
            },
        ]
        .into_iter()
        .chain(revoke)
        {
            let reason = g.policy_check(b, k).err();
            write!(s,"<button class='policy' data-action='policy:{key}' {}><div><b>{}</b><small>{description}</small>{}</div>{}</button>",if reason.is_some(){"disabled"}else{""},k.title(),reason.map(|msg|format!("<small class='missing'>{msg}</small>")).unwrap_or_default(),icon("right")).unwrap()
        }
        s += &button("open:governments", "branch", "All governments", "secondary");
        s
    }
    pub fn policy(&self, key: &str) {
        let k = match key {
            "visit" => Policy::Visit,
            "pact" => Policy::Pact,
            "leave" => Policy::Withdraw,
            "ban" => Policy::Embargo,
            "lift" => Policy::Lift,
            "revoke" => Policy::Revoke,
            _ => return,
        };
        send(Command::ForeignPolicy(
            self.g.provinces[self.selected].owner,
            k,
        ));
    }
    pub fn fallout(&self, b: usize) -> String {
        format!(
            "<div class='fallout'><b>If you attack</b>{}</div>",
            self.conflicts(Some(b), &[])
        )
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
