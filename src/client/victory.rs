//! Campaign goals, research funding and the final result.
use super::{
    art::{crest, icon},
    ui::button,
    *,
};
use crate::victory::{
    Board, CAPITAL_BONUS, PROGRAM,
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
                date(result.at),
                time(result.at),
                if result.won(r) {
                    format!("{} wins", REGIONS[r])
                } else {
                    "Final results".into()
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
                s += "<p class='tip'>Free play is active. The original winners are recorded above.</p>";
            } else if self.host() {
                s += "<p class='tip'>The clock has stopped. Continue on this map with the result preserved, or start a new campaign.</p>";
                s += &button("free-play", "play", "Continue in free play", "primary");
            } else {
                s += "<p class='tip'>This campaign has ended. The results are saved.</p>";
            }
            s += &button("open:rankings", "podium", "World rankings", "secondary");
            if self.portal {
                s += "<a href='/game/new' class='secondary'>New campaign</a>";
            } else if self.host() {
                s += &button("open:confirm", "flag", "New campaign", "secondary");
            }
            return s;
        }

        let board = g.victory_board(&self.w);
        let objective = match v.focus {
            None => "Complete any one path to win".into(),
            Some(Unification) => "Italian unification only".into(),
            Some(path) => format!("{} or Italian unification", path.title()),
        };
        let mut s = format!(
            "<div class='victory-head'>{}<div><b>{}</b><small>{objective}</small></div><button data-action='open:rankings'><small>{}</small><b>{}</b>{}</button></div>",
            crest(r),
            REGIONS[r],
            if v.enabled(Score) {
                "Score deadline"
            } else {
                "World rankings"
            },
            if v.enabled(Score) {
                date(v.deadline)
            } else {
                "No deadline".into()
            },
            icon("right")
        );
        if self.host() && g.speed == 0 {
            s += "<div class='goal-controls'>";
            if g.can_choose_victory() {
                s += &link("open:objectives", "Victory rules");
            }
            s += &link(
                &format!("jump:{}", 1440 - g.now % 1440),
                "Advance to midnight",
            );
            s += "</div>";
        }
        if !g.active_region(r) && self.portal {
            s += "<p class='tip'>Your government has no provinces. Open the campaign menu to return to the dashboard.</p>";
            return s;
        } else if !g.active_region(r) {
            s += "<p class='tip'>Your government has no provinces. Choose a free region to compete.</p>";
            s += &button("open:regions", "flag", "Change region", "secondary");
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
                    write!(s, "<p class='allied-watch'>You are part of the coalition led by {} · {}/{nights} nights</p>", REGIONS[b], p.streaks[i]).unwrap();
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
                    "{} · Science {}/{} stages",
                    REGIONS[b],
                    p.research.completed,
                    PROGRAM.len()
                ));
            }
        }
        if !threats.is_empty() {
            write!(
                s,
                "<p class='rival-watch'><b>Rivals in pursuit</b> &nbsp; {}</p>",
                threats.join(" &nbsp; · &nbsp; ")
            )
            .unwrap();
        }
        let peaceful = [Diplomacy, Commerce, Culture, Prosperity, Science];
        if peaceful.iter().any(|&p| v.enabled(p)) {
            s += "<h3>Peaceful paths</h3><p class='tip'>Stay at peace. Meet every target at consecutive midnights. A missed check resets that streak. Research pauses instead.</p><div class='goal-grid'>";
            for path in peaceful.into_iter().filter(|&p| v.enabled(p)) {
                s += &self.path_card(&board, path);
            }
            s += "</div>";
        }
        if v.enabled(Coalition) || v.enabled(Dominance) {
            s += "<h3>Alliances and territory</h3>";
            write!(s, "<p class='tip'>One point per province plus {CAPITAL_BONUS} per regional capital. Italy has {} points. You hold {}.</p>", board.total, board.regions[r].points).unwrap();
        }
        s += "<div class='goal-grid'>";
        for path in [Coalition, Dominance, Unification, Score]
            .into_iter()
            .filter(|&p| v.enabled(p))
        {
            s += &self.path_card(&board, path);
        }
        s += "</div><p class='tip'>Same-night winners share victory. Unification takes priority.";
        if v.enabled(Score) {
            s += " Score settles the campaign only if no other path wins.";
        }
        s += "</p>";
        s
    }

    fn path_card(&self, board: &Board, path: Path) -> String {
        let g = &self.g;
        let r = g.region;
        let progress = &g.victory.progress[r];
        let (symbol, hint) = match path {
            Diplomacy => (
                "branch",
                "Set Support in Diplomacy. Win support from players or visit computer governments. Negotiate four trade pacts.",
            ),
            Commerce => (
                "truck",
                "Imports and exports count for both partners on delivery. Keep both endpoints under their original owners.",
            ),
            Culture => (
                "people",
                "Adopt Cultural exchange. Host state visits and fund local relief.",
            ),
            Prosperity => (
                "heart",
                "Develop every province. Fund local jobs, keep stores supplied and reduce taxes.",
            ),
            Science => (
                "star",
                "Complete a market and fountains in one province. Fund each stage separately. Work advances at peaceful midnights while you have a qualifying province.",
            ),
            Coalition => (
                "globe",
                "Form a coalition of three to five players in Political. Keep the same members each midnight.",
            ),
            Dominance => (
                "flag",
                "Win provinces by agreement, civilian missions or military occupation. War is allowed.",
            ),
            Unification => (
                "crown",
                "Bring every province under one government by any means. The last transfer wins immediately.",
            ),
            Score => (
                "podium",
                "Lead the rankings at the deadline. Land, population, gold and garrisons contribute. Ties share the win.",
            ),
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
                "<small class='night-count{}'>{streak}/{nights} nights</small>",
                if streak > 0 { " counting" } else { "" }
            )
            .unwrap();
        } else if path == Score {
            write!(s, "<small>{}</small>", date(g.victory.deadline)).unwrap();
        } else if path == Unification {
            s += "<small>Immediate</small>";
        }
        s += "</header>";
        for goal in g.goals(board, r, path) {
            let met = goal.met();
            let value = if goal.binary {
                if met { "Yes".into() } else { "No".into() }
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
        write!(s, "<p>{hint}</p>").unwrap();
        match path {
            Science => s += &self.research_view(),
            Coalition => write!(s, "<p>Members · {}</p>", names(g.coalition(r))).unwrap(),
            Commerce if progress.partners != 0 => {
                write!(s, "<p>Partners · {}</p>", names(progress.partners)).unwrap()
            }
            _ => {}
        }
        s += "<footer>";
        match path {
            Diplomacy => s += &link("mode:0", "Political"),
            Coalition => s += &link("open:coalitions", "Coalitions"),
            Commerce => {
                s += &link("trade:0", "Exchange goods");
                s += &link("open:routes", "Shipments");
            }
            Culture => {
                s += &link("open:government", "Policies");
                s += &link("mode:0", "Political");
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
                s += &link(&format!("develop:{}", first(true)), "Jobs &amp; markets");
                s += &link(
                    &format!("services:{}", first(false)),
                    "Fountains &amp; relief",
                );
            }
            Unification | Dominance => s += &link("open:peace", "Peaceful missions"),
            Score => s += &link("open:rankings", "World rankings"),
        }
        s += "</footer></article>";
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
                "Complete".into()
            } else if current && research.funded {
                format!("Funded · {} / {} nights", research.work, stage.nights)
            } else {
                format!(
                    "{} gold · {} influence · {} nights",
                    number(stage.gold),
                    stage.influence,
                    stage.nights
                )
            };
            write!(
                s,
                "<div class='{}'><b>{}. {}</b><small>{status}</small></div>",
                if current { "current" } else { "" },
                i + 1,
                stage.name
            )
            .unwrap();
        }
        s += "</div>";
        if research.funded {
            if let Err(why) = g.science_ready(r) {
                write!(s, "<p class='blocked'>Paused · {why}</p>").unwrap();
            }
        } else {
            match g.science_check() {
                Ok(stage) => {
                    s += &button(
                        "fund-science",
                        "star",
                        &format!("Fund {}", stage.name),
                        "primary",
                    )
                }
                Err(why) => write!(s, "<p class='blocked'>{why}</p>").unwrap(),
            }
        }
        s
    }
}
