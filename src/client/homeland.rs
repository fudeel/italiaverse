//! A province of the player in the Political view: how far its people trust their government,
//! what it does against foreign spies, and who may cross its border.
use super::{
    art::{crest, icon},
    happiness::Deed,
    ui::button,
    *,
};
use crate::{
    borders::{self, Action},
    trust::{Care, FADES, FULL, GUARDS},
};
use std::fmt::Write;

fn act(order: Command) -> String {
    format!("act:{}", serde_json::to_string(&order).unwrap())
}
fn price((gold, power): (i64, i64)) -> String {
    let mut s = t!("treaty.gold", gold);
    if power > 0 {
        s += &format!(" · {}", t!("treaty.influence", power))
    }
    s
}
impl App {
    pub fn homeland(&self) -> String {
        self.trust_card() + &self.guard_card() + &self.border_card()
    }
    fn care(&self, care: Care, title: &str) -> String {
        let g = &self.g;
        let i = self.selected;
        Deed {
            action: act(Command::Care(i, care)),
            icon: care.icon(),
            title,
            effect: price(g.care_cost(i, care)),
            cost: format!("+{}%", g.care_gain(i, care)),
            blocked: g.care_check(i, care).err(),
        }
        .draw()
    }
    fn trust_card(&self) -> String {
        let p = &self.g.provinces[self.selected];
        let trust = p.trust.min(FULL);
        let mut s = format!(
            "<section class='esteem'><div class='line'><b>{}</b><strong>{trust}%</strong></div><div class='ladder'><i style='width:{trust}%'></i></div>",
            t!("trust.people")
        );
        if trust > 0 {
            let more = i64::from(trust) * crate::talents::POLITICS.influence.trust_pct / 100;
            write!(
                s,
                "<div class='reasons'><span class='positive'>{}</span><span class='positive'>{}</span><span class='negative'>{}</span></div>",
                t!("trust.influence", more),
                t!("trust.rivals", p.loyalty()),
                t!("trust.fades", FADES)
            )
            .unwrap()
        }
        s += "</section><div class='deeds'>";
        for care in [Care::Meeting, Care::Aid] {
            s += &self.care(care, care.title())
        }
        s + "</div>"
    }
    fn guard_card(&self) -> String {
        let g = &self.g;
        let i = self.selected;
        let level = g.provinces[i].guard;
        let mut s = format!(
            "<h3>{}</h3><section class='esteem guard'><div class='line'><b>{}</b><strong>+{}%</strong></div><div class='posts'>",
            Care::Guard.title(),
            t!("trust.risk"),
            g.watch(g.region) + g.guard(i)
        );
        for k in 0..GUARDS {
            s += if k < level {
                "<i class='on'></i>"
            } else {
                "<i></i>"
            }
        }
        s += "</div></section>";
        if level < GUARDS {
            s += &format!(
                "<div class='deeds'>{}</div>",
                self.care(Care::Guard, t!("trust.invest"))
            )
        }
        s
    }
    /// The governments that the border of the player is about.
    fn others(&self) -> Vec<usize> {
        let g = &self.g;
        let all = 0..REGIONS.len();
        all.filter(|&b| b != g.region && g.active_region(b))
            .collect()
    }
    /// The choice that all these governments share for a province, if there is one.
    fn shared(&self, i: usize, all: &[usize]) -> Option<Option<bool>> {
        let choice = |b: usize| self.g.border(i, b);
        let first = choice(*all.first()?);
        all.iter().all(|&b| choice(b) == first).then_some(first)
    }
    /// The sign of a border on the map, if its government chose one: on the player's own land
    /// whether anybody may cross it, on the land of others whether the player may.
    pub fn gate(&self, i: usize) -> Option<&'static str> {
        let g = &self.g;
        let mut all = self.others();
        if !g.owns(i) {
            all = vec![g.region]
        }
        all.iter().any(|&b| g.border(i, b).is_some()).then(|| {
            if all.iter().any(|&b| g.admits(i, b)) {
                "unlock"
            } else {
                "lock"
            }
        })
    }
    /// What a press on a region makes of its choice. It takes the one that all the others have
    /// where that is enough, so nothing stands in the way of a later treaty without need.
    fn turned(&self, i: usize, b: usize) -> Option<bool> {
        let g = &self.g;
        let wish = !g.admits(i, b);
        let effect = |c: Option<bool>| c.unwrap_or_else(|| g.treaty_opens(g.region, b));
        let mut rest = self.others();
        rest.retain(|&c| c != b);
        let fits = |c: &Option<bool>| effect(*c) == wish;
        let same = self.shared(i, &rest).filter(fits);
        same.or(Some(None).filter(fits)).unwrap_or(Some(wish))
    }
    fn border_card(&self) -> String {
        let g = &self.g;
        let (i, r) = (self.selected, g.region);
        let mut s = format!("<h3>{}</h3>", t!("borders.title"));
        if let Some(n) = g.neutral(r) {
            let (symbol, title) = if n.open {
                ("unlock", t!("neutrality.everybody"))
            } else {
                ("lock", t!("neutrality.nobody"))
            };
            return s + &button(
                "open:neutrality",
                symbol,
                &format!("{} · {title}", t!("neutrality.neutrality")),
                "secondary",
            );
        }
        let others = self.others();
        if others.is_empty() {
            return String::new();
        }
        let shared = self.shared(i, &others);
        s += "<div class='gates'>";
        for (choice, symbol, title) in [
            (Some(true), "unlock", t!("borders.open")),
            (Some(false), "lock", t!("borders.closed")),
            (None, "scroll", t!("borders.treaties")),
        ] {
            write!(
                s,
                "<button type='button' data-action='{}' aria-pressed='{}'>{}<span>{title}</span></button>",
                act(Command::Border(Action::Set(i, others.clone(), choice))),
                shared == Some(choice),
                icon(symbol)
            )
            .unwrap()
        }
        s += "</div>";
        let passing = others.iter().filter(|&&b| g.admits(i, b)).count();
        write!(
            s,
            "<button type='button' class='guests' data-action='gates' aria-expanded='{}'><span>{}</span><b class='positive'>{}{passing}</b><b class='negative'>{}{}</b>{}</button>",
            self.gates,
            t!("borders.choose"),
            icon("unlock"),
            icon("lock"),
            others.len() - passing,
            icon("right")
        )
        .unwrap();
        // Whoever has a word of the player takes it badly.
        let insulted = |&&b: &&usize| !g.human(b) && g.admits(i, b) && g.treaty_opens(r, b);
        if self.gates {
            s += "<div class='nations'>";
            for &b in &others {
                let (open, war) = (g.admits(i, b), g.diplomacy.at_war(r, b));
                let (symbol, title) = match (war, open) {
                    (true, _) => ("swords", t!("diplomacy.you_at_war")),
                    (_, true) => ("unlock", t!("borders.may_pass")),
                    _ => ("lock", t!("borders.may_not")),
                };
                let order = Command::Border(Action::Set(i, vec![b], self.turned(i, b)));
                write!(
                    s,
                    "<button type='button' data-action='{}' aria-pressed='{open}' title='{} · {title}' {}>{}<span>{}</span>{}</button>",
                    act(order),
                    REGIONS[b],
                    if war { "disabled" } else { "" },
                    crest(b),
                    REGIONS[b],
                    icon(symbol)
                )
                .unwrap()
            }
            s += "</div>"
        }
        if others.iter().any(|b| insulted(&b)) {
            write!(
                s,
                "<p class='tip'>{}</p>",
                t!("borders.insult", borders::INSULT)
            )
            .unwrap()
        }
        let mine = g.provinces[i].border;
        if g.provinces.iter().any(|p| p.owner == r && p.border != mine) {
            s += &button(
                &act(Command::Border(Action::Copy(i))),
                "map",
                t!("borders.copy"),
                "secondary",
            )
        }
        s
    }
    /// Whether the player may cross a foreign province, in one line.
    pub fn gate_line(&self) -> String {
        let open = self.g.admits(self.selected, self.g.region);
        let (class, symbol, text) = if open {
            ("positive", "unlock", t!("borders.open_you"))
        } else {
            ("negative", "lock", t!("borders.closed_you"))
        };
        format!("<p class='passing {class}'>{}{text}</p>", icon(symbol))
    }
}
