//! The opening peace and the neutral countries: how long the peace lasts and what it costs to
//! break it, the choice to be neutral, and the last warning before neutrality is lost.
use super::{
    art::{crest, icon},
    messages::safe,
    ui::button,
    *,
};
use crate::{
    neutrality::{Action, Loss, roads},
    peace::{MORE_PCT, PENALTY},
};
use std::fmt::Write;

/// An order that would end the neutrality of the player, until they decide.
pub struct Vow {
    cmd: Command,
    loss: Loss,
    /// The screen it came from, and whether that stays open for the answer.
    back: String,
    negotiating: bool,
}
/// Days and hours, for times too long for a clock.
pub fn span(m: i64) -> String {
    if m >= 1440 {
        t!("peace.days_hours", m / 1440, m % 1440 / 60)
    } else {
        duration(m)
    }
}
/// What a government loses with its neutrality, in the words of the order that ends it.
fn warning(loss: Loss) -> &'static str {
    match loss {
        Loss::Renounced => t!("neutrality.warn_renounce"),
        Loss::Coalition => t!("neutrality.warn_coalition"),
        Loss::Alliance => t!("neutrality.warn_alliance"),
        Loss::Pact => t!("neutrality.warn_pact"),
        Loss::Aid => t!("neutrality.warn_aid"),
        Loss::Spy => t!("neutrality.warn_spy"),
    }
}
fn list(class: &str, symbol: &str, lines: &[&str]) -> String {
    let mut s = format!("<ul class='terms {class}'>");
    for line in lines {
        write!(s, "<li>{}<span>{line}</span></li>", icon(symbol)).unwrap()
    }
    s + "</ul>"
}

impl App {
    /// Send an order. If it ends the neutrality of the player, they decide on a warning first.
    pub fn agree(&mut self, cmd: Command) {
        let Some(loss) = self.g.breaks_neutrality(&cmd) else {
            return send(cmd);
        };
        self.vow = Some(Vow {
            cmd,
            loss,
            back: self.dialog.clone(),
            negotiating: self.negotiating,
        });
        self.open("vow")
    }
    /// Go through with the order on the warning, or leave everything as it is.
    pub fn answer_vow(&mut self, yes: bool) {
        let Some(vow) = self.vow.take() else { return };
        self.open(&vow.back);
        if yes {
            self.negotiating = vow.negotiating;
            send(vow.cmd)
        }
    }
    pub fn vow_view(&self) -> String {
        let Some(vow) = &self.vow else {
            return String::new();
        };
        format!(
            "<p class='shortage'><b>{}</b></p><p>{}</p><div class='duo'>{}{}</div>",
            warning(vow.loss),
            t!("neutrality.what_losing_means"),
            button("vow:0", "shield", t!("neutrality.stay_neutral"), "primary"),
            button("vow:1", "alert", t!("neutrality.go_on"), "danger")
        )
    }
    /// One line on a deal that would end the neutrality of the player.
    pub fn vow_note(&self, from: usize, o: &crate::treaty::Offer) -> String {
        let loss = self.g.deal_breaks_neutrality(self.g.region, from, o);
        loss.map_or(String::new(), |loss| {
            format!(
                "<p class='shortage'><b>{}</b> {}</p>",
                t!("neutrality.you_will_lose"),
                warning(loss)
            )
        })
    }
    /// The state of the player in the Government screen, with the way to change it.
    pub fn neutrality_row(&self) -> String {
        let g = &self.g;
        let r = g.region;
        let (title, note) = if let Some(n) = g.neutral(r) {
            (t!("neutrality.you_neutral"), roads(n.open))
        } else if g.neutrality_lost(r).is_some() {
            (t!("neutrality.no_longer"), t!("neutrality.lost_for_good"))
        } else {
            (t!("neutrality.declare"), t!("neutrality.nobody_attacks"))
        };
        format!(
            "<h3>{}</h3><button type='button' class='row neutrality{}' data-action='open:neutrality'>{}<div><b>{title}</b><small>{note}</small></div>{}</button>",
            t!("neutrality.neutrality"),
            if g.neutral(r).is_some() { " on" } else { "" },
            icon("dove"),
            icon("right")
        )
    }
    /// The two ways to treat troops that want to cross: everybody or nobody.
    fn roads_choice(&self, open: bool) -> String {
        let mut s = format!(
            "<h3>{}</h3><div class='options-list'>",
            t!("neutrality.who_may_cross")
        );
        for (value, title, note) in [
            (
                true,
                t!("neutrality.everybody"),
                t!("neutrality.everybody_note"),
            ),
            (false, t!("neutrality.nobody"), t!("neutrality.nobody_note")),
        ] {
            write!(
                s,
                "<button data-action='roads:{}' aria-pressed='{}'><b>{title}</b><small>{note}</small></button>",
                u8::from(value),
                value == open
            )
            .unwrap()
        }
        s + &format!("</div><p class='tip'>{}</p>", t!("neutrality.no_favorites"))
    }
    pub fn neutrality_view(&self) -> String {
        let g = &self.g;
        let r = g.region;
        let rules = list(
            "",
            "check",
            &[
                t!("neutrality.nobody_attacks"),
                t!("neutrality.free_to_grow"),
            ],
        ) + &list(
            "against",
            "close",
            &[
                t!("neutrality.no_attacks"),
                t!("neutrality.no_help"),
                t!("neutrality.no_caught_spy"),
            ],
        );
        if let Some(n) = g.neutral(r) {
            return format!(
                "<p class='state'>{}<b>{}</b></p>{rules}{}<div class='duo'>{}</div>",
                icon("dove"),
                t!("neutrality.since", date(g, n.since)),
                self.roads_choice(n.open),
                button("renounce", "flag", t!("neutrality.renounce"), "danger")
            );
        }
        if let Some(at) = g.neutrality_lost(r) {
            return format!(
                "<p class='shortage'><b>{}</b> {}</p>",
                t!("neutrality.lost_on", date(g, at)),
                t!("neutrality.lost_for_good")
            );
        }
        let mut s = rules + &self.roads_choice(self.roads);
        let ends = g.neutrality_ends(r);
        if !ends.is_empty() {
            write!(s, "<h3>{}</h3><ul class='ends'>", t!("neutrality.ends_now")).unwrap();
            for line in ends {
                write!(s, "<li>{}</li>", safe(&line)).unwrap()
            }
            s += "</ul>"
        }
        let action = Action::Declare(self.roads);
        match g.neutrality_check(action) {
            Ok(()) => s += &button("neutral", "dove", t!("neutrality.declare"), "primary"),
            Err(why) => write!(s, "<p class='missing'>{why}</p>").unwrap(),
        }
        s
    }
    /// Open or close the roads: at once for a neutral country, in the draft for a new one.
    pub fn choose_roads(&mut self, open: bool) {
        match self.g.neutral(self.g.region) {
            Some(n) if n.open != open => {
                self.negotiating = true;
                send(Command::Neutrality(Action::Roads(open)))
            }
            Some(_) => (),
            None => {
                self.roads = open;
                self.dialog_view()
            }
        }
    }
    pub fn declare_neutrality(&mut self, yes: bool) {
        self.negotiating = true;
        self.agree(Command::Neutrality(if yes {
            Action::Declare(self.roads)
        } else {
            Action::Renounce
        }))
    }
    /// The time left on the chip beside the calendar.
    pub fn peace_clock(&self) -> String {
        self.g.peace_left().map_or(String::new(), span)
    }
    /// The chip itself, while the opening peace lasts.
    pub fn peace_chip(&self) -> String {
        let g = &self.g;
        if g.peace_left().is_none() {
            return String::new();
        }
        let broken = g.broke_peace(g.region);
        format!(
            "<button class='yield calm{}' data-action='open:opening' title='{}'>{}<b id='calm'>{}</b></button>",
            if broken { " broken" } else { "" },
            if broken {
                t!("peace.you_broke_it").to_owned()
            } else {
                t!("peace.opening_peace").to_owned()
            },
            icon("dove"),
            self.peace_clock()
        )
    }
    pub fn peace_view(&self) -> String {
        let g = &self.g;
        let Some(left) = g.peace_left() else {
            return format!("<p>{}</p>", t!("peace.over"));
        };
        let end = format!("{} · {}", date(g, g.peace.until), time(g, g.peace.until));
        let mut s = format!(
            "<p class='state'>{}<b>{}</b><small>{}</small></p>",
            icon("dove"),
            t!("time.left", span(left)),
            t!("peace.until", end)
        );
        if g.broke_peace(g.region) {
            write!(
                s,
                "<p class='shortage'><b>{}</b></p>",
                t!("peace.you_broke_it")
            )
            .unwrap()
        }
        s += &list("", "check", &[t!("peace.build_and_spy")]);
        write!(
            s,
            "<h3>{}</h3><div class='effects'>",
            t!("peace.attackers_pay")
        )
        .unwrap();
        for (n, label) in [
            (-PENALTY, t!("peace.speed")),
            (-PENALTY, t!("peace.strength")),
            (MORE_PCT - 100, t!("peace.conquest")),
            (MORE_PCT - 100, t!("peace.consumption")),
            (-PENALTY, t!("peace.production")),
        ] {
            write!(s, "<span class='effect bad'><b>{n:+}%</b> {label}</span>").unwrap()
        }
        write!(s, "</div><p class='tip'>{}</p>", t!("peace.only_attackers")).unwrap();
        if !g.peace.broken.is_empty() {
            write!(
                s,
                "<h3>{}</h3><div class='chips'>",
                t!("peace.who_broke_it")
            )
            .unwrap();
            for &(r, _) in &g.peace.broken {
                write!(
                    s,
                    "<span class='chip'>{}{}</span>",
                    crest(r),
                    self.leader(r)
                )
                .unwrap()
            }
            s += "</div>"
        }
        s
    }
    /// What an attack on these governments costs while the opening peace lasts.
    pub fn peace_note(&self, victims: &[usize]) -> String {
        let g = &self.g;
        let Some(left) = g.peace_left() else {
            return String::new();
        };
        let allowed = |&b: &usize| g.hostility_check(g.region, b).is_ok();
        if g.starts_war(g.region, victims) && victims.iter().all(allowed) {
            format!(
                "<p class='shortage'><b>{}</b> {}</p>",
                t!("peace.breaks"),
                t!("peace.breaks_note", PENALTY, span(left))
            )
        } else if g.broke_peace(g.region) {
            format!(
                "<p class='tip'>{}</p>",
                t!("peace.still_pays", PENALTY, span(left))
            )
        } else {
            String::new()
        }
    }
}
