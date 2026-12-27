//! Selection-specific controls shared by the map, the inspector and touch menu.
use super::{ui::button, *};
use crate::{
    coalitions::Action as Group,
    logistics::{Action as Trade, Payment},
};
use std::fmt::Write;

pub(super) fn action(cmd: Command, label: &str) -> String {
    let json = serde_json::to_string(&cmd)
        .unwrap()
        .replace('&', "&amp;")
        .replace('\'', "&#39;")
        .replace('<', "&lt;");
    format!("<button type='button' class='tiny' data-action='act:{json}'>{label}</button>")
}
fn hidden(k: &str, v: impl std::fmt::Display) -> String {
    format!("<input type='hidden' name='{k}' value='{v}'>")
}
fn form(id: &str, key: &str, fields: String, submit: &str) -> String {
    format!(
        "<form class='operations' id='{id}'>{}{fields}<button class='primary'>{submit}</button></form>",
        hidden("form", key)
    )
}
/// What is under construction at an intersection or in the depot of a town.
pub fn project(id: &str) -> &'static str {
    match id {
        "truck" => t!("site.truck"),
        "barricade" => t!("site.barricade"),
        "trap" => t!("site.trap"),
        _ => t!("site.warehouse"),
    }
}
impl App {
    pub fn operation(&self, f: &BTreeMap<String, String>) -> Option<Command> {
        let value = |k: &str| {
            f.get(k)
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or_default()
        };
        let i = self.selected;
        Some(Command::Trade(match f.get("form")?.as_str() {
            "create-group" => {
                return Some(Command::CoalitionOrder(Group::Create {
                    name: f.get("name")?.clone(),
                    charter: f.get("charter")?.clone(),
                    open: value("open") == 1,
                }));
            }
            "post" => Trade::Post {
                province: if self.g.owns(i) {
                    i
                } else {
                    self.g.home(&self.w)
                },
                wanted: value("wanted") == 1,
                good: value("good"),
                qty: value("qty") as i64,
                price: Payment {
                    good: trade::coin(value("coin")),
                    amount: value("price") as i64,
                },
                audience: trade::audience(value("to")),
            },
            _ => return None,
        }))
    }
    pub fn coalition_screen(&self, manage: bool) -> String {
        let g = &self.g;
        let r = g.region;
        let mut s = String::new();
        if manage && g.membership(r).is_none() {
            s += &form(
                "new-coalition",
                "create-group",
                format!(
                    "<label>{}<input name='name' required maxlength='32' placeholder='{}'></label><label>{}<input name='charter' maxlength='140' placeholder='{}'></label><label>{}<select name='open'><option value='1'>{}</option><option value='0'>{}</option></select></label>",
                    t!("word.name"),
                    t!("region.coalition_name"),
                    t!("region.charter"),
                    t!("region.shared_goals"),
                    t!("region.recruitment"),
                    t!("region.accept_applications"),
                    t!("region.invite_only")
                ),
                t!("council.make_coalition"),
            )
        }
        for c in &g.network.coalitions {
            let id = c.id;
            let leader = c.members[0];
            let member = c.members.contains(&r);
            write!(s, "<article class='operation-card'><div class='line'><h3>{}</h3><b>{} / 5</b></div><small>{} · {}</small><p>{}</p>", c.name, c.members.len(), if c.open{t!("region.applications_open")}else{t!("region.invite_only")}, t!("region.led_by", REGIONS[leader]), c.charter).unwrap();
            let row = |b: usize, ops: String| {
                format!(
                    "<div class='oprow'><span>{} · {}</span>{ops}</div>",
                    REGIONS[b],
                    g.player(b).map_or("", |p| &p.name)
                )
            };
            let do_it = |a, label: &str| action(Command::CoalitionOrder(a), label);
            for &b in &c.members {
                s += &row(
                    b,
                    if manage && r == leader && b != r {
                        do_it(Group::Remove(id, b), t!("word.remove"))
                    } else {
                        String::new()
                    },
                )
            }
            if !manage {
                s += "</article>";
                continue;
            }
            if r == leader && c.members.len() < 5 {
                for &b in &c.applications {
                    s += &row(
                        b,
                        do_it(Group::Review(id, b, true), t!("region.approve"))
                            + &do_it(Group::Review(id, b, false), t!("region.decline")),
                    )
                }
                for p in &g.players {
                    let b = p.region;
                    if g.membership(b).is_none()
                        && g.active_region(b)
                        && !c.applications.contains(&b)
                    {
                        s += &row(
                            b,
                            if c.invites.contains(&b) {
                                t!("region.invited").into()
                            } else {
                                do_it(Group::Invite(id, b), t!("region.invite"))
                            },
                        )
                    }
                }
            }
            if member {
                s += &do_it(
                    Group::Leave(id),
                    if c.members.len() == 1 {
                        t!("region.disband")
                    } else {
                        t!("region.leave_coalition")
                    },
                )
            } else if g.membership(r).is_none() && c.members.len() < 5 {
                if c.invites.contains(&r) {
                    s += &do_it(Group::Respond(id, true), t!("region.accept_invitation"));
                    s += &do_it(Group::Respond(id, false), t!("region.decline"))
                } else if c.applications.contains(&r) {
                    s += &do_it(Group::Withdraw(id), t!("region.withdraw_application"))
                } else if c.open {
                    s += &do_it(Group::Apply(id), t!("region.apply_join"))
                }
            }
            s += "</article>";
        }
        s
    }
    pub fn stock_grid(&self, values: crate::catalog::Stock) -> String {
        let mut s = String::from("<div class='stock-grid'>");
        for (k, v) in values.iter().enumerate() {
            write!(
                s,
                "<div title='{}'>{}<b>{}</b></div>",
                good(k),
                art::icon(art::GOOD_ICONS[k]),
                number(*v)
            )
            .unwrap()
        }
        s + "</div>"
    }
    pub fn balances(&self) -> String {
        let r = self.g.region;
        let stock = std::array::from_fn(|k| self.g.available_stock(r, self.selected, k));
        self.stock_grid(stock)
    }
    /// The intersections of the province, folded away. The map shows them too.
    pub fn road_list(&self) -> String {
        let mut s = String::from(&format!(
            "<details class='roads'><summary>{}</summary>",
            t!("region.road_intersections")
        ));
        for (a, x) in self
            .w
            .areas
            .iter()
            .enumerate()
            .filter(|(a, x)| x.province == self.selected && self.w.junction(*a))
        {
            let n = self.g.network.nodes.get(&a);
            let kind = if let Some(site) = self.g.sites_at(&self.w, a).first() {
                site.name()
            } else if n.is_some_and(|n| n.job.is_some()) {
                t!("region.under_construction")
            } else {
                ""
            };
            write!(s, "<button class='row' data-action='node:{a}'><div><b>{}</b></div><strong>{kind}</strong></button>", x.name).unwrap()
        }
        s + "</details>"
    }
    /// The troops of the player at an intersection, or how to get there.
    pub fn crossing_troops(&self, a: usize) -> String {
        let g = &self.g;
        let r = g.region;
        // They may be guests of whoever holds the place.
        let army = g.troops_of(&self.w, a, r);
        let holder = g.military_owner(&self.w, a);
        if holder != r && count(army) == 0 {
            return if g.hostility_check(r, holder).is_ok() {
                format!("<p class='tip'>{}</p>", t!("region.select_army_then_click"))
            } else {
                String::new()
            };
        }
        let mut s = String::from("<div class='duo'>");
        if count(army) > 0 {
            s += &button(
                &format!("station:{a}"),
                "swords",
                &t!("region.move_troops", count(army)),
                "primary",
            )
        }
        if holder == r {
            s += &button(
                &format!("muster:{a}"),
                "flag",
                t!("barracks.call_all_here"),
                "secondary",
            )
        }
        s + "</div>"
    }
}
