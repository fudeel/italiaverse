//! Campaign goals, research funding and the final result.
use super::{
    art::{crest, icon},
    ui::button,
    *,
};
use crate::victory::{
    Board, PROGRAM,
    Path::{self, *},
    TRACKS, names,
};
use std::fmt::Write;

fn link(action: &str, label: &str) -> String {
    format!(
        "<button class='goal-link' data-action='{action}'>{label}{}</button>",
        icon("right")
    )
}

impl App {
    pub fn victory_view(&self) -> String {
        let g = &self.g;
        let r = g.region;
        let v = &g.victory;
        if let Some(result) = &v.result {
            let mut s = format!(
                "<div class='finish-line'>{}<small>{} · {}</small><strong>{}</strong>",
                icon("trophy"),
                date(g, result.at),
                time(g, result.at),
                if result.won(r) {
                    t!("victory.wins", REGIONS[r])
                } else {
                    t!("victory.final_results").into()
                }
            );
            for win in &result.wins {
                write!(
                    s,
                    "<div><b>{}</b><span>{}</span></div>",
                    win.path.title(),
                    names(win.regions)
                )
                .unwrap();
            }
            s += "</div>";
            if v.free_play {
                s += &format!(
                    "<p class='tip'>{}</p>",
                    t!("victory.free_play_active_original")
                );
            } else if self.host() {
                s += &format!(
                    "<p class='tip'>{}</p>",
                    t!("victory.clock_has_stopped_continue")
                );
                s += &button(
                    "free-play",
                    "play",
                    t!("victory.continue_free_play"),
                    "primary",
                );
            } else {
                s += &format!(
                    "<p class='tip'>{}</p>",
                    t!("victory.campaign_has_ended_results")
                );
            }
            s += &button(
                "open:rankings",
                "podium",
                t!("dialogs.world_rankings"),
                "secondary",
            );
            if self.portal {
                s += &format!(
                    "<a href='/game/new' class='secondary'>{}</a>",
                    t!("victory.new_campaign")
                );
            } else if self.host() {
                s += &button(
                    "open:confirm",
                    "flag",
                    t!("victory.new_campaign"),
                    "secondary",
                );
            }
            return s;
        }

        let board = g.victory_board(&self.w);
        let objective = match v.focus {
            None => t!("victory.complete_any_one_path").into(),
            Some(Unification) => t!("victory.italian_unification_only").into(),
            Some(path) => t!("victory.or_italian_unification", path.title()),
        };
        let mut s = format!(
            "<div class='victory-head'>{}<div><b>{}</b><small>{objective}</small></div><button data-action='open:rankings'><small>{}</small><b>{}</b>{}</button></div>",
            crest(r),
            REGIONS[r],
            if v.enabled(Score) {
                t!("victory.score_deadline")
            } else {
                t!("dialogs.world_rankings")
            },
            if v.enabled(Score) {
                date(g, v.deadline)
            } else {
                t!("victory.no_deadline").into()
            },
            icon("right")
        );
        if self.host() && g.speed == 0 {
            s += "<div class='goal-controls'>";
            if g.can_choose_victory() {
                s += &link("open:objectives", t!("dialogs.victory_rules"));
            }
            s += &link(
                &format!("jump:{}", 1440 - g.now % 1440),
                t!("dialogs.advance_midnight"),
            );
            s += "</div>";
        }
        if !g.active_region(r) && self.portal {
            s += &format!(
                "<p class='tip'>{}</p>",
                t!("victory.government_has_no_provinces")
            );
            return s;
        } else if !g.active_region(r) {
            s += &format!(
                "<p class='tip'>{}</p>",
                t!("victory.government_has_no_provinces_2")
            );
            s += &button("open:regions", "flag", t!("hud.change_region"), "secondary");
            return s;
        }
        let mut threats = Vec::new();
        for (b, p) in v.progress.iter().enumerate() {
            if b == r {
                continue;
            }
            for (i, (path, nights)) in TRACKS.iter().enumerate() {
                if p.streaks[i] == 0 {
                    continue;
                }
                if *path == Coalition && p.coalition & (1 << r) != 0 {
                    write!(
                        s,
                        "<p class='allied-watch'>{} · {}</p>",
                        t!("victory.you_part_coalition_led", REGIONS[b]),
                        t!("victory.nights", p.streaks[i], nights)
                    )
                    .unwrap();
                } else {
                    threats.push(format!(
                        "{} · {} {}/{}",
                        REGIONS[b],
                        path.title(),
                        p.streaks[i],
                        nights
                    ));
                }
            }
            if p.research.completed > 0 || p.research.funded {
                threats.push(format!(
                    "{} · {}",
                    REGIONS[b],
                    t!(
                        "victory.science_stages",
                        p.research.completed,
                        PROGRAM.len()
                    )
                ));
            }
        }
        if !threats.is_empty() {
            write!(
                s,
                "<p class='rival-watch'><b>{}</b> &nbsp; {}</p>",
                t!("victory.rivals_pursuit"),
                threats.join(" &nbsp; · &nbsp; ")
            )
            .unwrap();
        }
        // The nearest path first.
        let mut paths: Vec<Path> = [
            Diplomacy,
            Commerce,
            Culture,
            Prosperity,
            Science,
            Coalition,
            Dominance,
            Unification,
            Score,
        ]
        .into_iter()
        .filter(|&p| v.enabled(p))
        .collect();
        paths.sort_by_key(|&p| std::cmp::Reverse(g.path_share(&board, g.region, p)));
        s += &format!(
            "<p class='tip'>{}</p><div class='goal-grid'>",
            t!("victory.reach_targets_one_path")
        );
        for path in paths {
            s += &self.path_card(&board, path);
        }
        s += "</div>";
        s
    }

    fn path_card(&self, board: &Board, path: Path) -> String {
        let g = &self.g;
        let r = g.region;
        let progress = &g.victory.progress[r];
        let (symbol, hint) = match path {
            Diplomacy => ("branch", t!("victory.make_friends_sign_trade")),
            Commerce => ("truck", t!("victory.trade_goods_other_regions")),
            Culture => ("people", t!("victory.be_admired_host_visits")),
            Prosperity => ("heart", t!("victory.give_every_town_market")),
            Science => ("star", t!("victory.fund_three_science_projects")),
            Coalition => ("globe", t!("victory.rule_italy_together_other")),
            Dominance => ("flag", t!("victory.hold_most_italy_by")),
            Unification => ("crown", t!("victory.take_every_province_you")),
            Score => ("podium", t!("victory.lead_rankings_last_day")),
        };
        let mut s = format!(
            "<article class='goal-card{}'><header>{}<b>{}</b>",
            if path == Science { " research" } else { "" },
            icon(symbol),
            path.title()
        );
        if let Some(i) = TRACKS.iter().position(|&(p, _)| p == path) {
            let nights = TRACKS[i].1;
            let streak = progress.streaks[i];
            write!(
                s,
                "<small class='night-count{}'>{}</small>",
                if streak > 0 { " counting" } else { "" },
                t!("victory.nights", streak, nights)
            )
            .unwrap();
        } else if path == Score {
            write!(s, "<small>{}</small>", date(g, g.victory.deadline)).unwrap();
        } else if path == Unification {
            s += &format!("<small>{}</small>", t!("victory.immediate"));
        }
        write!(
            s,
            "</header><p>{hint}</p><div class='track'><i style='width:{}%'></i></div><details><summary>{}</summary>",
            g.path_share(board, r, path),
            t!("victory.targets")
        )
        .unwrap();
        for goal in g.goals(board, r, path) {
            let met = goal.met();
            let value = if goal.binary {
                if met {
                    t!("word.yes").into()
                } else {
                    t!("word.no").into()
                }
            } else {
                format!(
                    "{} / {}",
                    number(goal.value as i64),
                    number(goal.target as i64)
                )
            };
            write!(
                s,
                "<div class='goal-row{}'><span>{}</span><b>{value}</b></div>",
                if met { " met" } else { "" },
                goal.label
            )
            .unwrap();
        }
        match path {
            Science => s += &self.research_view(),
            Coalition => write!(
                s,
                "<p>{} · {}</p>",
                t!("victory.members"),
                names(g.coalition(r))
            )
            .unwrap(),
            Commerce if progress.partners != 0 => write!(
                s,
                "<p>{} · {}</p>",
                t!("victory.partners"),
                names(progress.partners)
            )
            .unwrap(),
            _ => {}
        }
        s += "<footer>";
        match path {
            Diplomacy => s += &link("open:diplomacy", t!("word.diplomacy")),
            Coalition => s += &link("open:coalitions", t!("dialogs.coalitions")),
            Commerce => {
                s += &link("trade:0", t!("council.exchange_goods"));
                s += &link("open:routes", t!("victory.shipments"));
            }
            Culture => {
                s += &link("open:government", t!("victory.policies"));
                s += &link("open:diplomacy", t!("word.diplomacy"));
            }
            Prosperity | Science => {
                // Point both science shortcuts at the same town, preferring
                // somewhere that already has one of the two services.
                let home = g.home(&self.w);
                let campus = g
                    .provinces
                    .iter()
                    .enumerate()
                    .filter(|(_, p)| p.owner == r)
                    .max_by_key(|(i, p)| {
                        let services = u8::from(p.civic.market || p.civic.market_end.is_some())
                            + u8::from(p.civic.water || p.civic.water_end.is_some());
                        (services, *i == home)
                    })
                    .map_or(home, |(i, _)| i);
                let first = |market: bool| {
                    if path == Science {
                        return campus;
                    }
                    g.provinces
                        .iter()
                        .position(|p| {
                            p.owner == r
                                && if market {
                                    !p.civic.market && p.civic.market_end.is_none()
                                } else {
                                    !p.civic.water && p.civic.water_end.is_none()
                                }
                        })
                        .unwrap_or(home)
                };
                s += &link(
                    &format!("develop:{}", first(true)),
                    t!("victory.jobs_markets"),
                );
                s += &link(
                    &format!("services:{}", first(false)),
                    t!("victory.fountains_relief"),
                );
            }
            Unification | Dominance => s += &link("open:peace", t!("victory.peaceful_missions")),
            Score => s += &link("open:rankings", t!("dialogs.world_rankings")),
        }
        s += "</footer></details></article>";
        s
    }

    fn research_view(&self) -> String {
        let g = &self.g;
        let r = g.region;
        let research = g.victory.progress[r].research;
        let mut s = String::from("<div class='research-steps'>");
        for (i, stage) in PROGRAM.iter().enumerate() {
            let current = research.completed == i;
            let status = if i < research.completed {
                t!("victory.complete").into()
            } else if current && research.funded {
                format!(
                    "{} · {}",
                    t!("victory.funded_2"),
                    t!("victory.nights_2", research.work, stage.nights)
                )
            } else {
                format!(
                    "{} · {} · {}",
                    t!("treaty.gold", number(stage.gold)),
                    t!("treaty.influence", stage.influence),
                    t!("victory.nights_3", stage.nights)
                )
            };
            write!(
                s,
                "<div class='{}'><b>{}. {}</b><small>{status}</small></div>",
                if current { "current" } else { "" },
                i + 1,
                (stage.name)()
            )
            .unwrap();
        }
        s += "</div>";
        if research.funded {
            if let Err(why) = g.science_ready(r) {
                write!(s, "<p class='blocked'>{} · {why}</p>", t!("word.paused")).unwrap();
            }
        } else {
            match g.science_check() {
                Ok(stage) => {
                    s += &button(
                        "fund-science",
                        "star",
                        &t!("victory.fund", (stage.name)()),
                        "primary",
                    )
                }
                Err(why) => write!(s, "<p class='blocked'>{why}</p>").unwrap(),
            }
        }
        s
    }
}
