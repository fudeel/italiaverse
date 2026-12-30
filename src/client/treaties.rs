//! Deals, proposals and wars, after the Civilization VI deal screen and the Europa Universalis
//! casus belli. An AI government answers at once and the screen shows its reasons before
//! the deal is sent. A player answers from their own screen, so a proposal waits a day.
use super::{
    art::{crest, icon},
    council::{score, tone},
    messages::safe,
    ui::button,
    *,
};
use crate::{
    diplomacy::stance,
    lobby::Seat,
    treasury::MAX_TRIBUTE,
    treaty::{MAX_NOTE, Offer, PLEDGES, Pledge, Proposal, Term},
};
use std::fmt::Write;

/// The amount fields of a deal, in the order shown.
fn amounts() -> [(&'static str, &'static str); 3] {
    [
        ("gold", t!("treaties.gold_now")),
        ("tribute", t!("treaties.daily_10_days")),
        ("influence", t!("word.influence")),
    ]
}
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
        None => format!("<span class='who ai'>{}</span>", t!("dialogs.ai")),
    }
}

impl App {
    /// A government's card: crest, player, form of government and stance.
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
            "<div class='envoy'>{}<div><b>{}{}</b><small>{} · {}</small></div><div class='stance'><small>{}</small>{}</div></div><div class='chips'>{}</div>",
            crest(b),
            REGIONS[b],
            seat(g.player(b)),
            g.government(b).form.title(),
            t!("treaties.rank", rank),
            t!("treaties.toward_you", stance(v)),
            score(v),
            if ties.is_empty() {
                format!("<span class='chip'>{}</span>", t!("treaties.no_treaties"))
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
            s += &button(
                &format!("peace:{b}"),
                "branch",
                t!("treaties.offer_peace"),
                "primary",
            );
        } else {
            s += &button(
                &format!("deal:{b}"),
                "deal",
                t!("council.make_deal"),
                "primary",
            );
            s += &button("open:war", "swords", t!("treaties.declare_war"), "danger");
        }
        s += "</div>";
        s += &self.message_link(b);
        if let Some(p) = g.diplomacy.pending(b, a) {
            s += &self.proposal_card(p)
        }
        if let Some(p) = g.diplomacy.pending(a, b) {
            s += &self.proposal_card(p)
        }
        s
    }
    /// Every government, deals waiting and wars.
    fn proposal_card(&self, p: &Proposal) -> String {
        let g = &self.g;
        let a = g.region;
        let mine = p.from == a;
        let other = if mine { p.offer.to } else { p.from };
        let mut s = format!(
            "<div class='proposal'>{}<div><b>{}</b><small>{}</small><p>{}</p>{}{}</div></div><div class='duo'>",
            crest(other),
            if mine {
                t!("warehouse.to", self.leader(other))
            } else {
                t!("warehouse.from", self.leader(other))
            },
            if mine {
                format!(
                    "{} · {}",
                    t!("treaties.waiting"),
                    t!("treaties.expires", duration(p.until - g.now))
                )
            } else {
                t!("treaties.expires_2", duration(p.until - g.now))
            },
            g.summary(&self.w, p.from, &p.offer),
            if p.offer.note.is_empty() {
                String::new()
            } else {
                format!(
                    "<blockquote dir='auto'>{}</blockquote>",
                    safe(&p.offer.note)
                )
            },
            self.vow_note(p.from, &p.offer)
        );
        if mine {
            s += &button(
                &format!("retract:{}", p.id),
                "close",
                t!("command.withdraw"),
                "secondary",
            )
        } else {
            let check = g.offer_check(&self.w, p.from, &p.offer);
            s += &button(
                &format!("counter:{}", p.id),
                "deal",
                t!("treaties.counter"),
                "secondary",
            );
            s += &button(
                &format!("answer:{}:0", p.id),
                "close",
                t!("region.decline"),
                "secondary",
            );
            if let Err(why) = check {
                write!(s, "</div><p class='missing'>{why}</p><div class='duo'>").unwrap()
            } else {
                s += &button(
                    &format!("answer:{}:1", p.id),
                    "deal",
                    t!("treaties.accept"),
                    "primary",
                )
            }
        }
        s += "</div>";
        s
    }
    pub fn proposals_view(&self) -> String {
        let g = &self.g;
        let a = g.region;
        let mut s = String::new();
        for (title, mine) in [
            (t!("treaties.answer_2"), false),
            (t!("treaties.sent"), true),
        ] {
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
            s += &format!("<p>{}</p>", t!("treaties.no_proposals_open_government"))
        }
        s += &button(
            "open:diplomacy",
            "branch",
            t!("treaties.active_coalitions"),
            "secondary",
        );
        s
    }
    /// The deal screen: what each side gives, the treaties both sign and, for an AI
    /// government, how it weighs the offer.
    pub fn deal_view(&self) -> String {
        let g = &self.g;
        let a = g.region;
        let b = self.draft.to;
        let mut s = format!(
            "<div class='parties'><div>{}<b>{}</b><small>{}</small></div>{}<div>{}<b>{}</b>{}</div></div><div class='sides'>",
            crest(a),
            REGIONS[a],
            t!("hud.you"),
            icon("deal"),
            crest(b),
            REGIONS[b],
            seat(g.player(b))
        );
        for (side, owner, title, terms) in [
            ("give", a, t!("treaties.you_give"), &self.draft.give),
            ("take", b, t!("treaties.you_ask"), &self.draft.take),
        ] {
            write!(s, "<section><h3>{title}</h3><div class='fields'>").unwrap();
            for (key, label) in amounts() {
                let max = match key {
                    "gold" if self.funds(owner) => g.regions[owner].gold,
                    "gold" => g.trade.gold_limit(owner),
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
            s += "</div><small class='tip'>";
            if self.funds(owner) {
                s += &t!("treaties.has_gold", number(g.regions[owner].gold));
                s += " · "
            }
            write!(
                s,
                "{} · {}</small><div class='chips' data-scroll id='land-{side}'>",
                t!("treaty.influence", number(g.regions[owner].power)),
                t!("treaties.provinces")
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
        s += &format!("</div><h3>{}</h3><div class='pledges'>", t!("hud.treaties"));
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
                "<div class='pledge' aria-pressed='true'><b>{}</b><small>{} · {}</small></div>",
                t!("treaty.passage"),
                t!(
                    "treaties.through_theirs",
                    t!("count.local_areas", self.draft.passage.len())
                ),
                t!("treaties.10_days")
            )
            .unwrap()
        }
        s += "</div>";
        // Only a player reads words. A computer government weighs the terms alone.
        if g.human(b) {
            write!(
                s,
                "<label class='enclosed'><span>{}<output id='note-count'>{}</output></span><textarea data-live='deal-note' rows='2' maxlength='{MAX_NOTE}' placeholder='{}'>{}</textarea></label>",
                t!("treaties.message_optional"),
                self.note_count(),
                t!("messages.placeholder"),
                safe(&self.draft.note)
            )
            .unwrap()
        }
        write!(s, "<div id='verdict'>{}</div>", self.verdict()).unwrap();
        s
    }
    fn note_count(&self) -> String {
        format!("{} / {MAX_NOTE}", self.draft.note.chars().count())
    }
    /// Whether the deal can be sent, its price for a player and, for an AI government, its
    /// answer in advance.
    pub fn verdict(&self) -> String {
        let g = &self.g;
        let a = g.region;
        let o = &self.draft;
        let mut s = String::new();
        let cost = g.proposal_cost(o.to);
        let check = g.proposal_check(&self.w, o);
        if check.is_ok() {
            s += &self.vow_note(a, o)
        }
        if let Err(why) = &check {
            write!(s, "<p class='missing'>{why}</p>").unwrap()
        } else if let Some(p) = g.player(o.to) {
            write!(
                s,
                "<p class='tip'><b>{}</b> {} {}</p>",
                p.name,
                t!(
                    "treaties.decides_offer_waits_hours",
                    crate::treaty::PROPOSAL_MINUTES / 60
                ),
                t!("treaties.price_not_returned", number(cost))
            )
            .unwrap()
        } else if o.gift() {
            s += &format!(
                "<p class='tip'>{} · {}</p>",
                t!("treaties.gift_always_accepted"),
                t!("treaties.their_opinion_5")
            )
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
                    t!("treaties.they_would_accept")
                } else {
                    t!("treaties.they_would_refuse")
                },
                tone(total)
            )
            .unwrap();
        }
        write!(
            s,
            "<div class='duo'>{}<button type='button' class='primary' data-action='propose' {}>{}<span>{}</span></button></div>",
            button("clear-deal", "close", t!("treaties.clear"), "secondary"),
            if check.is_err() { "disabled" } else { "" },
            icon("deal"),
            if cost > 0 {
                format!(
                    "{} · {}",
                    t!("treaties.send_proposal"),
                    t!("treaty.gold", number(cost))
                )
            } else {
                t!("treaties.send_proposal").into()
            }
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
            "deal-note" => {
                o.note = data.chars().take(MAX_NOTE).collect();
                html("note-count", &self.note_count());
                return;
            }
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
            ..Default::default()
        };
        self.open("deal");
        self.negotiating = true;
        send(Command::Answer(id, false))
    }
    /// The last look before a declaration of war: its justification, its price in
    /// opinion, and who joins the other side.
    pub fn war_view(&self) -> String {
        let g = &self.g;
        let a = g.region;
        let b = self.peer;
        let mut s = format!(
            "<div class='envoy'>{}<div><b>{}{}</b><small>{} · {}</small></div></div>",
            crest(b),
            REGIONS[b],
            seat(g.player(b)),
            g.government(b).form.title(),
            t!("barracks.troops", number(g.garrisons(b)))
        );
        let check = g.declare_check(b);
        let cause = g.casus_belli(&self.w, a, b);
        write!(
            s,
            "<div class='casus'><small>{}</small><b>{}</b><span>{}</span></div>",
            t!("treaties.casus_belli"),
            cause.title(),
            cause.detail()
        )
        .unwrap();
        let allies = g.war_allies(a, b);
        if !allies.is_empty() {
            write!(
                s,
                "<p class='shortage'>{}</p>",
                t!(
                    "treaties.join_war_their_side",
                    allies
                        .iter()
                        .map(|&c| REGIONS[c])
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            )
            .unwrap()
        }
        if g.diplomacy
            .bond(a, b, crate::treaty::Accord::Access)
            .is_some()
        {
            s += &format!(
                "<p class='tip'>{}</p>",
                t!("treaties.open_borders_them_end")
            )
        }
        s += &self.peace_note(&[b]);
        s += &self.fallout(b);
        s += &format!(
            "<p class='tip'>{}</p>",
            t!("treaties.war_score_grows_every")
        );
        match check {
            Ok(()) => s += &button("declare", "swords", t!("treaties.declare_war"), "danger"),
            Err(why) => write!(s, "<p class='missing'>{why}</p>").unwrap(),
        }
        s += &button(&format!("peer:{b}"), "close", t!("word.back"), "secondary");
        s
    }
    /// Every government, the ones that matter most first, then the coalitions.
    pub fn diplomacy_screen(&self) -> String {
        let g = &self.g;
        let r = g.region;
        let d = &g.diplomacy;
        let asks = d.proposals.iter().filter(|p| p.offer.to == r).count();
        let mut s = String::new();
        if asks > 0 {
            s += &button(
                "open:proposals",
                "deal",
                &t!("treaties.answer", asks),
                "primary",
            )
        }
        let mut list: Vec<usize> = (0..20).filter(|&b| b != r && g.active_region(b)).collect();
        list.sort_by_key(|&b| (self.tie(b), std::cmp::Reverse(d.opinion[b][r].abs())));
        s += "<div class='ranks governments'>";
        for b in list {
            let (key, label, _) = super::hud::all_ties()[self.tie(b)];
            let v = d.opinion[b][r];
            write!(
                s,
                "<button class='rank {key}' data-action='peer:{b}'>{}<div><b>{}</b><small>{}{}</small></div>{}{}</button>",
                crest(b),
                self.leader(b),
                stance(v),
                if key == "neutral" {
                    String::new()
                } else {
                    format!(" · {label}")
                },
                council::score(v),
                icon("right")
            )
            .unwrap()
        }
        s += &format!("</div><h3>{}</h3>", t!("dialogs.coalitions"));
        s += &if g.network.coalitions.is_empty() {
            button(
                "open:coalitions",
                "people",
                t!("treaties.found_coalition"),
                "secondary",
            )
        } else {
            self.coalition_screen(false)
                + &button(
                    "open:coalitions",
                    "people",
                    t!("treaties.manage_coalitions"),
                    "secondary",
                )
        };
        s
    }
    /// Governments ranked by score, after the Civilization VI world rankings.
    pub fn rankings_view(&self) -> String {
        let g = &self.g;
        let a = g.region;
        let points = match g.scale {
            Scale::Units => t!("treaties.5_per_population_level"),
            Scale::Legacy => t!("treaties.legacy_points"),
        };
        let mut s = format!(
            "<p class='tip'>{} · {}</p><div class='ranks'>",
            t!("word.score"),
            t!("treaties.100_per_province_1", points)
        );
        for (n, r) in g.ranking().into_iter().enumerate() {
            let land = g.provinces.iter().filter(|p| p.owner == r).count();
            let troops = g.garrisons(r);
            // What others have in their treasury is their secret.
            let gold = if self.funds(r) {
                let gold = super::ui::compact(g.regions[r].gold);
                format!(" · {}", t!("treaty.gold", gold))
            } else {
                String::new()
            };
            write!(
                s,
                "<button class='rank{}' data-action='{}'><em>{}</em>{}<div><b>{}{}</b><small>{} · {} · {}{gold}</small></div><strong>{}</strong></button>",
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
                t!("treaties.provinces_2", land),
                t!("barracks.troops", super::ui::compact(troops)),
                number(g.score(r))
            )
            .unwrap()
        }
        s += "</div>";
        s
    }
}
