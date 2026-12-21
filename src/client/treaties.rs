//! Deals, proposals and wars, after the Civilization VI deal screen and the Europa Universalis
//! casus belli. An AI government answers at once and the screen shows its reasons before
//! the deal is sent. A player answers from their own screen, so a proposal waits a day.
use super::{
    art::{crest, icon},
    council::{score, tone},
    ui::button,
    *,
};
use crate::{
    diplomacy::stance,
    lobby::Seat,
    treasury::MAX_TRIBUTE,
    treaty::{Offer, PLEDGES, Pledge, Proposal, Term},
};
use std::fmt::Write;

/// The amount fields of a deal, in the order shown.
const AMOUNTS: [(&str, &str); 3] = [
    ("gold", "Gold now"),
    ("tribute", "Daily, 10 days"),
    ("influence", "Influence"),
];
fn amount(terms: &[Term], key: &str) -> i64 {
    terms
        .iter()
        .find_map(|&t| match (t, key) {
            (Term::Gold(n), "gold") | (Term::Tribute(n), "tribute") => Some(n),
            (Term::Influence(n), "influence") => Some(n),
            _ => None,
        })
        .unwrap_or(0)
}
fn seat(s: Option<&Seat>) -> String {
    match s {
        Some(p) => format!(
            "<span class='who'><i class='seat{}'></i>{}</span>",
            if p.online { " on" } else { "" },
            p.name
        ),
        None => "<span class='who ai'>AI</span>".into(),
    }
}

impl App {
    /// A government's card: crest, player, form of government, reputation and stance.
    pub fn envoy(&self, b: usize) -> String {
        let g = &self.g;
        let a = g.region;
        let v = g.diplomacy.opinion[b][a];
        let rank = g
            .ranking()
            .iter()
            .position(|&r| r == b)
            .map_or(0, |n| n + 1);
        let ties = self.ties(b);
        format!(
            "<div class='envoy'>{}<div><b>{}{}</b><small>{} · reputation {} · rank {rank}</small></div><div class='stance'><small>{} toward you</small>{}</div></div><div class='chips'>{}</div>",
            crest(b),
            REGIONS[b],
            seat(g.player(b)),
            g.government(b).form.title(),
            g.diplomacy.trust[b],
            stance(v),
            score(v),
            if ties.is_empty() {
                "<span class='chip'>No treaties</span>".into()
            } else {
                ties.iter()
                    .map(|t| format!("<span class='chip'>{t}</span>"))
                    .collect::<String>()
            }
        ) + &self.peer_actions(b)
    }
    fn peer_actions(&self, b: usize) -> String {
        let g = &self.g;
        let a = g.region;
        let mut s = String::from("<div class='duo'>");
        if g.diplomacy.at_war(a, b) {
            s += &button(&format!("peace:{b}"), "branch", "Offer peace", "primary");
        } else {
            s += &button(&format!("deal:{b}"), "deal", "Make a deal", "primary");
            s += &button("open:war", "swords", "Declare war", "danger");
        }
        s += "</div>";
        if let Some(p) = g.diplomacy.pending(b, a) {
            s += &self.proposal_card(p)
        }
        if let Some(p) = g.diplomacy.pending(a, b) {
            s += &self.proposal_card(p)
        }
        s
    }
    /// Every government, deals waiting and wars.
    pub fn diplomacy_view(&self) -> String {
        let g = &self.g;
        let a = g.region;
        let d = &g.diplomacy;
        let trust = d.trust[a];
        let mut s = format!(
            "<div class='summary'><div><small>Reputation</small><b class='{}'>{trust}</b><span>{}</span></div><div><small>Wars</small><b>{}</b><span>War score from battles and captures</span></div><div><small>Allies</small><b>{}</b><span>Join your defensive wars</span></div></div>",
            if trust >= 50 { "positive" } else { "negative" },
            if trust >= 50 {
                "Trusted. AI governments accept deals more easily"
            } else {
                "Distrusted. Surprise wars and broken treaties cost reputation"
            },
            d.enemies(a).count(),
            d.allies(a).len()
        );
        let waiting = d.proposals.iter().filter(|p| p.offer.to == a).count();
        let sent = d.proposals.iter().filter(|p| p.from == a).count();
        if waiting + sent > 0 {
            write!(
                s,
                "<button class='policy ask' data-action='open:proposals'><div><b>Proposals · {waiting} to answer</b><small>{sent} sent and waiting for an answer</small></div>{}</button>",
                icon("right")
            )
            .unwrap()
        }
        let wars: Vec<_> = d
            .wars
            .iter()
            .filter(|w| w.attacker == a || w.defender == a)
            .collect();
        if !wars.is_empty() {
            s += "<h3>Wars</h3>";
            for w in wars {
                let b = if w.attacker == a {
                    w.defender
                } else {
                    w.attacker
                };
                let score_now = w.score_for(a);
                write!(
                    s,
                    "<div class='war'>{}<div><b>{}</b><small>{} · {} · since {}</small><div class='tug'><i style='left:{}%'></i></div></div><strong class='{}'>{score_now:+}</strong>{}</div>",
                    crest(b),
                    self.leader(b),
                    w.cause.title(),
                    if w.attacker == a { "you attacked" } else { "they attacked" },
                    date(w.since),
                    (score_now as i32 + 100) / 2,
                    tone(score_now),
                    button(&format!("peace:{b}"), "branch", "Offer peace", "tiny")
                )
                .unwrap()
            }
        }
        s += "<h3>Governments</h3>";
        let mut ids: Vec<usize> = (0..20).filter(|&b| b != a && g.active_region(b)).collect();
        ids.sort_by_key(|&b| (!g.human(b), self.tie(b), -d.opinion[b][a]));
        for b in ids {
            let v = d.opinion[b][a];
            write!(
                s,
                "<button class='diplomat' data-action='peer:{b}'>{}<span><b>{}{}</b><small>{} · {} · {}</small></span>{}{}</button>",
                crest(b),
                REGIONS[b],
                seat(g.player(b)),
                stance(v),
                self.tie_label(b),
                g.government(b).form.title(),
                score(v),
                icon("right")
            )
            .unwrap()
        }
        s
    }
    /// One proposal with the buttons its reader may press.
    fn proposal_card(&self, p: &Proposal) -> String {
        let g = &self.g;
        let a = g.region;
        let mine = p.from == a;
        let other = if mine { p.offer.to } else { p.from };
        let mut s = format!(
            "<div class='proposal'>{}<div><b>{}</b><small>{}</small><p>{}</p></div></div><div class='duo'>",
            crest(other),
            if mine {
                format!("To {}", self.leader(other))
            } else {
                format!("From {}", self.leader(other))
            },
            if mine {
                format!("Waiting · expires in {}", duration(p.until - g.now))
            } else {
                format!("Expires in {}", duration(p.until - g.now))
            },
            g.summary(&self.w, p.from, &p.offer)
        );
        if mine {
            s += &button(
                &format!("retract:{}", p.id),
                "close",
                "Withdraw",
                "secondary",
            )
        } else {
            let check = g.offer_check(&self.w, p.from, &p.offer);
            s += &button(&format!("counter:{}", p.id), "deal", "Counter", "secondary");
            s += &button(
                &format!("answer:{}:0", p.id),
                "close",
                "Decline",
                "secondary",
            );
            if let Err(why) = check {
                write!(s, "</div><p class='missing'>{why}</p><div class='duo'>").unwrap()
            } else {
                s += &button(&format!("answer:{}:1", p.id), "deal", "Accept", "primary")
            }
        }
        s += "</div>";
        s
    }
    pub fn proposals_view(&self) -> String {
        let g = &self.g;
        let a = g.region;
        let mut s = String::new();
        for (title, mine) in [("To answer", false), ("Sent", true)] {
            let list: Vec<_> = g
                .diplomacy
                .proposals
                .iter()
                .filter(|p| if mine { p.from == a } else { p.offer.to == a })
                .collect();
            if list.is_empty() {
                continue;
            }
            write!(s, "<h3>{title}</h3>").unwrap();
            for p in list {
                s += &self.proposal_card(p)
            }
        }
        if s.is_empty() {
            s += "<p>No proposals. Open a government from the ribbon to make a deal.</p>"
        }
        s += &button("open:diplomacy", "branch", "All governments", "secondary");
        s
    }
    /// The deal screen: what each side gives, the treaties both sign and, for an AI
    /// government, how it weighs the offer.
    pub fn deal_view(&self) -> String {
        let g = &self.g;
        let a = g.region;
        let b = self.draft.to;
        let mut s = format!(
            "<div class='parties'><div>{}<b>{}</b><small>You</small></div>{}<div>{}<b>{}</b>{}</div></div><div class='sides'>",
            crest(a),
            REGIONS[a],
            icon("deal"),
            crest(b),
            REGIONS[b],
            seat(g.player(b))
        );
        for (side, owner, title, terms) in [
            ("give", a, "You give", &self.draft.give),
            ("take", b, "You ask", &self.draft.take),
        ] {
            write!(s, "<section><h3>{title}</h3><div class='fields'>").unwrap();
            for (key, label) in AMOUNTS {
                let max = match key {
                    "gold" => g.regions[owner].gold,
                    "tribute" => MAX_TRIBUTE,
                    _ => g.regions[owner].power,
                };
                write!(
                    s,
                    "<label>{label}<input type='number' min='0' max='{}' step='{}' value='{}' data-live='{side}:{key}' name='{side}-{key}'></label>",
                    max.max(0),
                    if key == "influence" { 1 } else { 10 },
                    amount(terms, key)
                )
                .unwrap()
            }
            write!(
                s,
                "</div><small class='tip'>Has {} gold · {} influence · provinces</small><div class='chips' data-scroll id='land-{side}'>",
                number(g.regions[owner].gold),
                number(g.regions[owner].power)
            )
            .unwrap();
            let mut land: Vec<usize> = (0..g.provinces.len())
                .filter(|&i| g.provinces[i].owner == owner)
                .collect();
            // Provinces on the border between the two come first.
            let other = if side == "give" { b } else { a };
            land.sort_by_key(|&i| {
                !self.w.places[i]
                    .neighbors
                    .iter()
                    .any(|&j| g.provinces[j].owner == other)
            });
            for i in land {
                write!(
                    s,
                    "<button class='chip' data-action='cede:{side}:{i}' aria-pressed='{}'>{}</button>",
                    terms.contains(&Term::Province(i)),
                    self.w.places[i].city()
                )
                .unwrap()
            }
            s += "</div></section>";
        }
        s += "</div><h3>Treaties</h3><div class='pledges'>";
        for (k, p) in PLEDGES.iter().enumerate() {
            let on = self.draft.pledges.contains(p);
            let probe = Offer {
                to: b,
                pledges: vec![*p],
                ..Default::default()
            };
            let why = if on {
                None
            } else {
                g.offer_check(&self.w, a, &probe).err()
            };
            write!(
                s,
                "<button class='pledge' data-action='pledge:{k}' aria-pressed='{on}' {}><b>{}</b><small>{}</small></button>",
                if why.is_some() { "disabled" } else { "" },
                p.title(),
                why.unwrap_or_else(|| p.detail().into())
            )
            .unwrap()
        }
        if !self.draft.passage.is_empty() {
            write!(
                s,
                "<div class='pledge' aria-pressed='true'><b>Passage</b><small>Through {} of theirs · 10 days</small></div>",
                crate::passage::plural(self.draft.passage.len(), "local area")
            )
            .unwrap()
        }
        write!(s, "</div><div id='verdict'>{}</div>", self.verdict()).unwrap();
        s
    }
    /// Whether the deal can be sent and, for an AI government, its answer in advance.
    pub fn verdict(&self) -> String {
        let g = &self.g;
        let a = g.region;
        let o = &self.draft;
        let mut s = String::new();
        let check = g.offer_check(&self.w, a, o);
        if let Err(why) = &check {
            write!(s, "<p class='missing'>{why}</p>").unwrap()
        } else if let Some(p) = g.player(o.to) {
            write!(
                s,
                "<p class='tip'><b>{}</b> decides. The offer waits {} hours, then lapses.</p>",
                p.name,
                crate::treaty::PROPOSAL_MINUTES / 60
            )
            .unwrap()
        } else if o.gift() {
            s += "<p class='tip'>A gift is always accepted · their opinion +5</p>"
        } else {
            let total = g.acceptance(&self.w, a, o);
            s += "<div class='weigh'>";
            for (why, v) in g.consider(&self.w, a, o) {
                write!(
                    s,
                    "<div class='line'><span>{why}</span><b class='{}'>{v:+}</b></div>",
                    tone(v)
                )
                .unwrap()
            }
            write!(
                s,
                "<div class='line total'><span>{}</span><b class='{}'>{total:+}</b></div></div>",
                if total >= 0 {
                    "They would accept"
                } else {
                    "They would refuse"
                },
                tone(total)
            )
            .unwrap();
        }
        write!(
            s,
            "<div class='duo'>{}<button type='button' class='primary' data-action='propose' {}>{}<span>Send proposal</span></button></div>",
            button("clear-deal", "close", "Clear", "secondary"),
            if check.is_err() { "disabled" } else { "" },
            icon("deal")
        )
        .unwrap();
        s
    }
    /// Open the deal screen with a government. Peace starts from a peace treaty.
    pub fn start_deal(&mut self, b: usize, peace: bool) {
        if b >= 20 || b == self.g.region || !self.g.active_region(b) {
            return;
        }
        self.peer = b;
        if self.draft.to != b || peace {
            self.draft = Offer {
                to: b,
                pledges: if peace { vec![Pledge::Peace] } else { vec![] },
                ..Default::default()
            };
        }
        self.open("deal")
    }
    /// Change one part of the deal from the screen.
    pub fn edit_deal(&mut self, cmd: &str, data: &str) {
        let o = &mut self.draft;
        match cmd {
            "give" | "take" => {
                let Some((key, v)) = data.split_once(':') else {
                    return;
                };
                let n = v
                    .parse::<i64>()
                    .unwrap_or(0)
                    .clamp(0, crate::game::MAX_FUNDS);
                let terms = if cmd == "give" {
                    &mut o.give
                } else {
                    &mut o.take
                };
                terms.retain(|&t| {
                    !matches!(
                        (t, key),
                        (Term::Gold(_), "gold")
                            | (Term::Tribute(_), "tribute")
                            | (Term::Influence(_), "influence")
                    )
                });
                if n > 0 {
                    terms.push(match key {
                        "gold" => Term::Gold(n),
                        "tribute" => Term::Tribute(n),
                        _ => Term::Influence(n),
                    })
                }
                html("verdict", &self.verdict());
                return;
            }
            "cede" => {
                let Some((side, i)) = data.split_once(':') else {
                    return;
                };
                let Ok(i) = i.parse::<usize>() else { return };
                let terms = if side == "give" {
                    &mut o.give
                } else {
                    &mut o.take
                };
                if let Some(k) = terms.iter().position(|&t| t == Term::Province(i)) {
                    terms.remove(k);
                } else {
                    terms.push(Term::Province(i))
                }
            }
            "pledge" => {
                let Some(&p) = data.parse::<usize>().ok().and_then(|k| PLEDGES.get(k)) else {
                    return;
                };
                if let Some(k) = o.pledges.iter().position(|&q| q == p) {
                    o.pledges.remove(k);
                } else {
                    o.pledges.push(p)
                }
            }
            _ => {
                self.draft = Offer {
                    to: o.to,
                    ..Default::default()
                }
            }
        }
        self.dialog_view()
    }
    /// Decline a proposal and open the deal screen with its terms, turned around.
    pub fn counter(&mut self, id: u32) {
        let r = self.g.region;
        let Some(p) = self
            .g
            .diplomacy
            .proposals
            .iter()
            .find(|p| p.id == id && p.offer.to == r)
            .cloned()
        else {
            return;
        };
        self.peer = p.from;
        self.draft = Offer {
            to: p.from,
            give: p.offer.take.clone(),
            take: p.offer.give.clone(),
            pledges: p.offer.pledges.clone(),
            passage: vec![],
        };
        self.open("deal");
        self.negotiating = true;
        send(Command::Answer(id, false))
    }
    /// The last look before a declaration of war: its justification, its price in
    /// reputation and opinion, and who joins the other side.
    pub fn war_view(&self) -> String {
        let g = &self.g;
        let a = g.region;
        let b = self.peer;
        let mut s = format!(
            "<div class='envoy'>{}<div><b>{}{}</b><small>{} · {} troops</small></div></div>",
            crest(b),
            REGIONS[b],
            seat(g.player(b)),
            g.government(b).form.title(),
            number(
                g.provinces
                    .iter()
                    .filter(|p| p.owner == b)
                    .map(|p| p.troops as i64)
                    .sum()
            )
        );
        let check = g.declare_check(b);
        let cause = g.casus_belli(&self.w, a, b);
        write!(
            s,
            "<div class='casus'><small>Casus belli</small><b>{}</b><span>{}</span><strong class='{}'>Reputation {:+}</strong></div>",
            cause.title(),
            cause.detail(),
            tone(cause.trust() * 2),
            cause.trust()
        )
        .unwrap();
        let allies = g.war_allies(a, b);
        if !allies.is_empty() {
            write!(
                s,
                "<p class='shortage'>{} join the war on their side</p>",
                allies
                    .iter()
                    .map(|&c| REGIONS[c])
                    .collect::<Vec<_>>()
                    .join(", ")
            )
            .unwrap()
        }
        if g.diplomacy
            .bond(a, b, crate::treaty::Accord::Access)
            .is_some()
        {
            s += "<p class='tip'>Open borders with them end</p>"
        }
        s += &self.fallout(b);
        s += "<p class='tip'>War score grows with every battle won and province taken. Peace brings a truce of five days.</p>";
        match check {
            Ok(()) => s += &button("declare", "swords", "Declare war", "danger"),
            Err(why) => write!(s, "<p class='missing'>{why}</p>").unwrap(),
        }
        s += &button(&format!("peer:{b}"), "close", "Back", "secondary");
        s
    }
    /// What an attack on government `b` means now, for the army panel and the march plan.
    pub fn war_line(&self, b: usize) -> String {
        let g = &self.g;
        let a = g.region;
        if a == b {
            return String::new();
        }
        if let Some(w) = g.diplomacy.war(a, b) {
            format!(
                "<button class='policy war' data-action='peer:{b}'><div><b>At war with {}</b><small>{} · war score {:+}</small></div>{}</button>",
                REGIONS[b],
                w.cause.title(),
                w.score_for(a),
                icon("right")
            )
        } else if let Err(why) = g.hostility_check(a, b) {
            format!("<p class='missing'>Protected · {why}</p>")
        } else {
            let c = g.casus_belli(&self.w, a, b);
            let allies = g.war_allies(a, b);
            format!(
                "<p class='shortage'>An attack declares war · {} · reputation {:+}{}</p>",
                c.title(),
                c.trust(),
                if allies.is_empty() {
                    String::new()
                } else {
                    format!(
                        " · {} join them",
                        allies
                            .iter()
                            .map(|&c| REGIONS[c])
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }
            )
        }
    }
    /// Governments ranked by score, after the Civilization VI world rankings.
    pub fn rankings_view(&self) -> String {
        let g = &self.g;
        let a = g.region;
        let points = match g.scale {
            Scale::Units => "5 per population level, 2 per troop",
            Scale::Legacy => "1 per 20,000 people, 1 per 200 troops",
        };
        let mut s = format!(
            "<p class='tip'>Score · 100 per province, {points}, 1 per 50 gold, plus reputation</p><div class='ranks'>"
        );
        for (n, r) in g.ranking().into_iter().enumerate() {
            let land = g.provinces.iter().filter(|p| p.owner == r).count();
            let troops: i64 = g
                .provinces
                .iter()
                .filter(|p| p.owner == r)
                .map(|p| p.troops as i64)
                .sum();
            write!(
                s,
                "<button class='rank{}' data-action='{}'><em>{}</em>{}<div><b>{}{}</b><small>{} · {} provinces · {} troops · {} gold · reputation {}</small></div><strong>{}</strong></button>",
                if r == a { " own" } else { "" },
                if r == a {
                    "open:government".into()
                } else {
                    format!("peer:{r}")
                },
                n + 1,
                crest(r),
                REGIONS[r],
                seat(g.player(r)),
                g.government(r).form.title(),
                land,
                super::ui::compact(troops),
                super::ui::compact(g.regions[r].gold),
                g.diplomacy.trust[r],
                number(g.score(r))
            )
            .unwrap()
        }
        s += "</div>";
        s
    }
}
