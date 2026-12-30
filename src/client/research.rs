//! The research screen, after Conflict of Nations: a tab per branch, a row per line of
//! projects, a column per level, and a side panel with running projects and the selection.
//! Tabs, rows and columns come from `data/research.json`, so new projects need no code here.
use super::{
    art::{GOOD_ICONS, icon},
    barracks::model,
    ui::button,
    *,
};
use crate::catalog::{BRANCH, Development, TREE, Technology, item, known};
use std::fmt::Write;

/// Unit upgrades share the tab of this branch.
const ARMY: &str = "Army";

/// Projects that follow one another, drawn as one row.
struct Track {
    name: &'static str,
    steps: Vec<&'static Technology>,
}
#[derive(Clone, Copy, PartialEq)]
enum Stage {
    Done,
    Active,
    Ready,
    Locked,
}
impl Stage {
    fn class(self) -> &'static str {
        match self {
            Self::Done => "done",
            Self::Active => "active",
            Self::Ready => "ready",
            Self::Locked => "locked",
        }
    }
    fn badge(self) -> String {
        match self {
            Self::Done => icon("check"),
            Self::Locked => icon("lock"),
            _ => String::new(),
        }
    }
}

fn branches() -> Vec<&'static str> {
    let mut list: Vec<&str> = vec![];
    for t in TREE.iter() {
        if !list.contains(&t.branch.as_str()) {
            list.push(&t.branch)
        }
    }
    if !list.contains(&ARMY) {
        list.push(ARMY)
    }
    list
}
/// Rows of a branch. A project joins the named `track`, or the row of a prerequisite that
/// ends below its level, or starts a row of its own.
fn tracks(branch: &str) -> Vec<Track> {
    let mut steps: Vec<&'static Technology> = TREE.iter().filter(|t| t.branch == branch).collect();
    steps.sort_by_key(|t| t.level);
    let mut rows: Vec<Track> = vec![];
    for t in steps {
        let row = rows.iter().position(|row| {
            if t.track.is_empty() {
                row.steps.iter().any(|p| t.requires.contains(&p.id))
                    && row.steps.iter().all(|p| p.level < t.level)
            } else {
                row.name == t.track
            }
        });
        match row {
            Some(k) => rows[k].steps.push(t),
            None => rows.push(Track {
                name: if t.track.is_empty() {
                    &t.name
                } else {
                    &t.track
                },
                steps: vec![t],
            }),
        }
    }
    rows
}
/// Level and the total investment that opens it, for the columns of a branch.
fn columns(branch: &str) -> Vec<(usize, i64)> {
    let mut list: Vec<(usize, i64)> = TREE.iter().map(|t| (t.level, t.min_investment)).collect();
    if branch == ARMY {
        for level in 1..=LIMIT as usize {
            if list.iter().all(|c| c.0 != level) {
                list.push((level, 0))
            }
        }
    }
    list.sort();
    list.dedup_by_key(|c| c.0);
    list
}
fn picture(t: &'static Technology) -> &'static str {
    if !t.model.is_empty() {
        &t.model
    } else if let Some(u) = BRANCH
        .iter()
        .position(|id| t.unlocks.iter().any(|x| x == id))
    {
        // A project that unlocks a unit shows that unit.
        MODELS[u]
    } else if t.branch == ARMY {
        "soldier"
    } else {
        "tower"
    }
}
fn node(action: &str, stage: Stage, chosen: bool, mesh: &str, name: &str, note: &str) -> String {
    format!(
        "<button class='lab-node {}' data-action='study:{action}' aria-pressed='{chosen}'><span class='gem'>{}<i>{}</i></span><b>{name}</b><small>{note}</small></button>",
        stage.class(),
        model(mesh),
        stage.badge()
    )
}
/// One requirement with a tick, or a lock and a link to what is missing.
fn need(met: bool, label: &str, link: Option<&str>) -> String {
    let (tag, action) = match link {
        Some(id) => ("button", format!(" data-action='study:{id}'")),
        None => ("div", String::new()),
    };
    format!(
        "<{tag} class='lab-need{}'{action}>{}<span>{label}</span></{tag}>",
        if met { " met" } else { "" },
        icon(if met { "check" } else { "lock" })
    )
}
fn price(symbol: &str, label: &str, cost: i64, have: i64) -> String {
    format!(
        "<div class='lab-price{}'>{}<span>{label}</span><b>{}</b></div>",
        if have < cost { " short" } else { "" },
        icon(symbol),
        number(cost)
    )
}
fn order(cmd: Command, label: &str, class: &str) -> String {
    let json = serde_json::to_string(&cmd).unwrap();
    format!("<button type='button' class='{class}' data-action='act:{json}'>{label}</button>")
}

impl App {
    fn stage(&self, d: &Development, t: &Technology) -> Stage {
        if d.completed.contains(&t.id) {
            Stage::Done
        } else if self.g.study_check(t).is_err() {
            Stage::Locked
        } else if d.paid(&t.id) > 0 {
            Stage::Active
        } else {
            Stage::Ready
        }
    }
    fn lab_branch(&self) -> &'static str {
        let list = branches();
        list.iter()
            .copied()
            .find(|b| *b == self.lab)
            .unwrap_or(list[0])
    }
    /// The selected project of this tab, or the one that makes most sense to fund next.
    fn lab_choice(&self, branch: &str) -> String {
        let d = &self.g.network.regions[self.g.region];
        let unit = self
            .study
            .strip_prefix("unit:")
            .and_then(|u| u.parse::<usize>().ok())
            .is_some_and(|u| u < self.g.levels[self.g.region].len());
        if unit && branch == ARMY
            || TREE
                .iter()
                .any(|t| t.id == self.study && t.branch == branch)
        {
            return self.study.clone();
        }
        let steps: Vec<_> = tracks(branch).into_iter().flat_map(|t| t.steps).collect();
        [Stage::Active, Stage::Ready, Stage::Locked, Stage::Done]
            .into_iter()
            .find_map(|stage| steps.iter().find(|t| self.stage(d, t) == stage))
            .map_or("unit:0".into(), |t| t.id.clone())
    }
    /// Select a tab or a project. A project opens the tab it belongs to.
    pub fn browse_lab(&mut self, cmd: &str, data: &str) {
        if cmd == "lab" {
            let k = data.parse().unwrap_or(0);
            self.lab = branches().get(k).copied().unwrap_or_default().into();
            self.study.clear()
        } else {
            if let Some(t) = TREE.iter().find(|t| t.id == data) {
                self.lab = t.branch.clone()
            } else if data.starts_with("unit:") {
                self.lab = ARMY.into()
            }
            self.study = data.into()
        }
        self.dialog = "research".into();
        self.dialog_view()
    }
    pub fn research_screen(&self) -> String {
        let g = &self.g;
        let d = &g.network.regions[g.region];
        let branch = self.lab_branch();
        let choice = self.lab_choice(branch);
        let columns = columns(branch);
        let mut s = String::from(&format!(
            "<div class='lab'><section class='lab-main'><nav class='lab-tabs' aria-label='{}'>",
            t!("research.research_branches")
        ));
        for (k, b) in branches().into_iter().enumerate() {
            let ready = TREE
                .iter()
                .filter(|t| {
                    t.branch == b && matches!(self.stage(d, t), Stage::Ready | Stage::Active)
                })
                .count();
            write!(
                s,
                "<button data-action='lab:{k}' aria-pressed='{}'>{}{}</button>",
                b == branch,
                known(b),
                if ready > 0 {
                    format!(
                        "<b class='badge' title='{}'>{ready}</b>",
                        t!("research.projects_you_can_fund")
                    )
                } else {
                    String::new()
                }
            )
            .unwrap()
        }
        write!(
            s,
            "</nav><div class='lab-scroll' data-scroll id='lab-{}'><div class='lab-grid' style='--cols:{}'><div class='lab-head'><b>{}</b><small>{}</small></div>",
            branch.replace(|c: char| !c.is_ascii_alphanumeric(), "-"),
            columns.len(),
            number(d.invested),
            t!("research.gold_invested")
        )
        .unwrap();
        for &(level, min) in &columns {
            let open = d.invested >= min;
            write!(
                s,
                "<div class='lab-head{}{}'><b>{}</b><small>{}</small></div>",
                if open { " open" } else { "" },
                if level == d.level() { " current" } else { "" },
                t!("barracks.level", level),
                if open {
                    t!("research.stage_open").into()
                } else {
                    t!("research.gold_go", number(min - d.invested))
                }
            )
            .unwrap()
        }
        let mut row = |mesh: &str, name: &str, note: &str, cells: Vec<(usize, String)>| {
            write!(
                s,
                "<div class='lab-line'>{}<span><b>{name}</b><small>{note}</small></span></div>",
                model(mesh)
            )
            .unwrap();
            let first = cells.iter().map(|c| c.0).min().unwrap_or(0);
            let last = cells.iter().map(|c| c.0).max().unwrap_or(0);
            for &(level, min) in &columns {
                write!(
                    s,
                    "<div class='lab-cell{}{}'>",
                    if d.invested >= min { " open" } else { "" },
                    if (first..last).contains(&level) {
                        " link"
                    } else {
                        ""
                    }
                )
                .unwrap();
                for (_, html) in cells.iter().filter(|c| c.0 == level) {
                    s += html
                }
                s += "</div>"
            }
        };
        for t in tracks(branch) {
            let cells = t
                .steps
                .iter()
                .map(|t| {
                    let stage = self.stage(d, t);
                    let cost = item(&t.id).gold;
                    let note = match stage {
                        Stage::Done => t!("research.unlocked").into(),
                        Stage::Active => {
                            t!("research.funded", d.paid(&t.id) * 100 / cost.max(1))
                        }
                        _ => t!("treaty.gold", number(cost)),
                    };
                    let html = node(
                        &t.id,
                        stage,
                        choice == t.id,
                        picture(t),
                        known(&t.name),
                        &note,
                    );
                    (t.level, html)
                })
                .collect();
            let done = t
                .steps
                .iter()
                .filter(|t| d.completed.contains(&t.id))
                .count();
            row(
                picture(t.steps[0]),
                known(t.name),
                &t!("word.of", done, t.steps.len()),
                cells,
            )
        }
        if branch == ARMY {
            for (u, now) in g.levels[g.region].into_iter().enumerate() {
                let name = unit(u);
                let key = format!("unit:{u}");
                let trained = !self.training_sites(u).is_empty();
                let cells = (1..=LIMIT)
                    .map(|level| {
                        let stage = if level <= now {
                            Stage::Done
                        } else if level == now + 1 && trained {
                            Stage::Ready
                        } else {
                            Stage::Locked
                        };
                        let html = node(
                            &key,
                            stage,
                            choice == key && level == (now + 1).min(LIMIT),
                            MODELS[u],
                            &t!("camp.lv", name, level),
                            if level == 1 {
                                t!("research.base_unit")
                            } else {
                                t!("research.strength")
                            },
                        );
                        (level as usize, html)
                    })
                    .collect();
                row(MODELS[u], name, &t!("barracks.level", now), cells)
            }
        }
        s += "</div></div></section><aside class='lab-side'>";
        s += &self.lab_progress(d, &choice);
        s += &match choice.strip_prefix("unit:") {
            Some(u) => self.lab_unit(u.parse().unwrap_or(0)),
            None => TREE
                .iter()
                .find(|t| t.id == choice)
                .map_or(String::new(), |t| self.lab_project(d, t)),
        };
        s + "</aside></div>"
    }
    fn lab_progress(&self, d: &Development, choice: &str) -> String {
        let mut s = String::from(&format!("<h3>{}</h3>", t!("research.progress")));
        let running: Vec<_> = TREE
            .iter()
            .filter(|t| d.paid(&t.id) > 0 && !d.completed.contains(&t.id))
            .collect();
        if running.is_empty() {
            write!(
                s,
                "<div class='lab-job free'>{}<span><b>{}</b><small>{}</small></span></div>",
                icon("star"),
                t!("research.nothing_funded_yet"),
                t!("research.pick_glowing_project")
            )
            .unwrap()
        }
        for t in running {
            let cost = item(&t.id).gold;
            let paid = d.paid(&t.id);
            write!(
                s,
                "<button class='lab-job' data-action='study:{}' aria-pressed='{}'>{}<span><b>{}</b><span class='track'><i style='width:{}%'></i></span><small>{}</small></span></button>",
                t.id,
                t.id == choice,
                model(picture(t)),
                known(&t.name),
                paid * 100 / cost.max(1),
                t!("market.gold", number(paid), number(cost))
            )
            .unwrap()
        }
        s
    }
    fn lab_card(mesh: &str, title: &str, note: &str, effects: &[String]) -> String {
        let mut s = format!(
            "<section class='lab-info'><header>{}<div><b>{title}</b><small>{note}</small></div></header><ul>",
            model(mesh)
        );
        for e in effects {
            write!(s, "<li>{e}</li>").unwrap()
        }
        s + "</ul>"
    }
    fn lab_project(&self, d: &Development, t: &'static Technology) -> String {
        let g = &self.g;
        let wallet = &g.regions[g.region];
        let p = item(&t.id);
        let paid = d.paid(&t.id);
        let left = (p.gold - paid).max(0);
        let stage = self.stage(d, t);
        let mut s = Self::lab_card(
            picture(t),
            known(&t.name),
            &format!("{} · {}", known(&t.branch), t!("barracks.level", t.level)),
            &t.effects(),
        );
        if stage == Stage::Done {
            return s + &need(true, t!("research.unlocked_whole_region"), None) + "</section>";
        }
        if t.min_investment > 0 {
            s += &need(
                d.invested >= t.min_investment,
                &t!("research.gold_invested_research", number(t.min_investment)),
                None,
            )
        }
        for q in t
            .requires
            .iter()
            .filter_map(|id| TREE.iter().find(|q| q.id == *id))
        {
            s += &need(d.completed.contains(&q.id), known(&q.name), Some(&q.id))
        }
        s += "<div class='lab-prices'>";
        s += &price("coins", t!("word.gold"), left, wallet.gold);
        if p.power > 0 {
            s += &price("crown", t!("word.influence"), p.power, wallet.power)
        }
        s += "</div>";
        if stage == Stage::Locked {
            return s + "</section>";
        }
        s += "<div class='lab-buy'>";
        let part = (p.gold / 4).max(1).min(wallet.gold).min(left);
        if part > 0 && part < left {
            s += &order(
                Command::InvestTech(t.id.clone(), part, paid),
                &t!("research.pay_gold", number(part)),
                "secondary",
            )
        }
        if wallet.gold >= left && wallet.power >= p.power {
            s += &order(
                Command::InvestTech(t.id.clone(), left, paid),
                t!("research.unlock_now"),
                "primary",
            )
        } else {
            s += &format!(
                "<button type='button' class='primary' disabled>{}</button>",
                t!("research.unlock_now")
            )
        }
        s + "</div></section>"
    }
    /// Your cities that can train a unit, with the slot of the building. The capital first.
    fn training_sites(&self, u: usize) -> Vec<(usize, usize)> {
        let g = &self.g;
        let home = g.home(&self.w);
        let mut sites: Vec<(usize, usize)> = (0..self.w.places.len())
            .filter(|&i| g.owns(i))
            .filter_map(|i| g.camps[i].slot(KINDS[u]).map(|slot| (i, slot)))
            .collect();
        sites.sort_by_key(|&(i, _)| i != home);
        sites
    }
    /// A unit upgrade is paid by one city with the right training building.
    fn lab_unit(&self, u: usize) -> String {
        let g = &self.g;
        let now = g.levels[g.region][u];
        let mut s = Self::lab_card(
            MODELS[u],
            unit(u),
            &t!("research.level", now, LIMIT),
            &[t!("research.25_strength_per_level").into()],
        );
        if now >= LIMIT {
            return s + &need(true, t!("research.highest_level_reached"), None) + "</section>";
        }
        let sites = self.training_sites(u);
        let ready = sites
            .iter()
            .find(|&&(i, slot)| g.plan(i, Task::Research(slot)).is_ok());
        let Some(&(i, slot)) = ready.or(sites.first()) else {
            return s
                + &need(false, &t!("research.build_first", KINDS[u].name()), None)
                + "</section>";
        };
        let city = self.w.places[i].city();
        s += &need(true, &t!("economy.in", KINDS[u].name(), city), None);
        if let Ok((cost, industry, _)) = g.job_quote(i, Task::Research(slot)) {
            s += "<div class='lab-prices'>";
            s += &price("coins", t!("word.gold"), cost.0, g.regions[g.region].gold);
            let goods = [cost.1, cost.2, cost.3].into_iter().chain(industry);
            for (k, n) in goods.enumerate().filter(|(_, n)| *n > 0) {
                s += &price(GOOD_ICONS[k], good(k), n, g.available_stock(g.region, i, k))
            }
            s += "</div>"
        }
        s += "<div class='lab-buy'>";
        match g.plan(i, Task::Research(slot)) {
            Ok(_) => {
                s += &order(
                    Command::UpgradeUnit(i, slot, now),
                    &t!("research.upgrade_level", now + 1),
                    "primary",
                )
            }
            Err(why) => {
                write!(s, "<p class='missing'>{why}</p>").unwrap();
                s += &button(
                    &format!("go:{i}"),
                    "focus",
                    &t!("research.go", city),
                    "secondary",
                )
            }
        }
        s + "</div></section>"
    }
}
