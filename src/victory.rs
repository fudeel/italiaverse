//! Campaign goals. The host checks every government at the same instant, using
//! the same requirements the client shows in the victory screen.
use crate::{
    diplomacy::FRIEND,
    game::Game,
    geo::{REGIONS, World},
    politics::Card,
};
use serde::{Deserialize, Serialize};

const DAY: i64 = 1440;
const SEASON: i64 = 365 * DAY;
const REGION_MASK: u32 = (1 << 20) - 1;
pub const CAPITAL_BONUS: u32 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Path {
    Diplomacy,
    Commerce,
    Culture,
    Prosperity,
    Science,
    Coalition,
    Dominance,
    Unification,
    Score,
}
use Path::*;

pub const PATHS: [Path; 9] = [
    Diplomacy,
    Commerce,
    Culture,
    Prosperity,
    Science,
    Coalition,
    Dominance,
    Unification,
    Score,
];

/// Paths measured at consecutive midnights. The order also indexes the save.
pub const TRACKS: [(Path, u8); 6] = [
    (Diplomacy, 5),
    (Commerce, 3),
    (Culture, 4),
    (Prosperity, 5),
    (Coalition, 5),
    (Dominance, 3),
];
impl Path {
    pub fn title(self) -> &'static str {
        match self {
            Diplomacy => t!("word.diplomacy"),
            Commerce => t!("victory.trade_leadership"),
            Culture => t!("victory.cultural_influence"),
            Prosperity => t!("victory.civic_prosperity"),
            Science => t!("victory.scientific_breakthrough"),
            Coalition => t!("victory.coalition"),
            Dominance => t!("victory.territorial_dominance"),
            Unification => t!("victory.italian_unification"),
            Score => t!("victory.world_score"),
        }
    }
}

pub struct Stage {
    pub name: fn() -> &'static str,
    pub gold: i64,
    pub influence: i64,
    pub nights: u8,
}

pub static PROGRAM: std::sync::LazyLock<[Stage; 3]> = std::sync::LazyLock::new(|| {
    [
        Stage {
            name: || t!("victory.research_campus"),
            gold: crate::catalog::item("campus").gold,
            influence: crate::catalog::item("campus").power,
            nights: 2,
        },
        Stage {
            name: || t!("victory.satellite_prototype"),
            gold: crate::catalog::item("satellite").gold,
            influence: crate::catalog::item("satellite").power,
            nights: 3,
        },
        Stage {
            name: || t!("victory.earth_observation_launch"),
            gold: crate::catalog::item("launch").gold,
            influence: crate::catalog::item("launch").power,
            nights: 4,
        },
    ]
});

#[derive(Default, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Research {
    pub completed: usize,
    pub funded: bool,
    pub work: u8,
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    pub streaks: [u8; TRACKS.len()],
    /// The exact allies credited on the previous qualifying midnight, including the leader.
    pub coalition: u32,
    pub goods: u64,
    pub partners: u32,
    pub research: Research,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Win {
    pub path: Path,
    /// One bit per government. A coalition shares a single win.
    pub regions: u32,
}

pub fn names(mask: u32) -> String {
    REGIONS
        .iter()
        .enumerate()
        .filter_map(|(r, &name)| (mask & (1 << r) != 0).then_some(name))
        .collect::<Vec<_>>()
        .join(", ")
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ResultCard {
    pub at: i64,
    pub wins: Vec<Win>,
}

impl ResultCard {
    pub fn won(&self, r: usize) -> bool {
        self.wins.iter().any(|win| win.regions & (1 << r) != 0)
    }
    pub fn summary(&self) -> String {
        self.wins
            .iter()
            .map(|win| {
                let winners = names(win.regions);
                if win.path == Unification {
                    t!("victory.unified_italy", winners)
                } else {
                    t!("victory.won_by", winners, win.path.title())
                }
            })
            .collect::<Vec<_>>()
            .join(" · ")
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Victory {
    /// Optional campaign objective. Complete unification always ends the game.
    #[serde(default)]
    pub focus: Option<Path>,
    pub deadline: i64,
    pub progress: [Progress; 20],
    pub result: Option<ResultCard>,
    pub free_play: bool,
}

impl Default for Victory {
    fn default() -> Self {
        Self {
            focus: None,
            deadline: SEASON,
            progress: Default::default(),
            result: None,
            free_play: false,
        }
    }
}

impl Victory {
    pub fn enabled(&self, path: Path) -> bool {
        path == Unification || self.focus.is_none_or(|selected| selected == path)
    }

    pub fn finished(&self) -> bool {
        self.result.is_some() && !self.free_play
    }
    pub(crate) fn delivery(&mut self, a: usize, b: usize, units: u64) {
        if self.result.is_none() && self.enabled(Commerce) {
            for (r, other) in [(a, b), (b, a)] {
                let progress = &mut self.progress[r];
                progress.goods = progress.goods.saturating_add(units);
                progress.partners |= 1 << other;
            }
        }
    }
}

/// A numeric target or a yes/no requirement for the victory screen.
#[derive(Clone, Copy, Debug)]
pub struct Goal {
    pub label: &'static str,
    pub value: u64,
    pub target: u64,
    pub binary: bool,
}
impl Goal {
    pub fn met(&self) -> bool {
        self.value >= self.target
    }
}
fn goal(label: &'static str, value: u64, target: u64) -> Goal {
    Goal {
        label,
        value,
        target,
        binary: false,
    }
}
fn condition(label: &'static str, met: bool) -> Goal {
    Goal {
        binary: true,
        ..goal(label, u64::from(met), 1)
    }
}

#[derive(Default, Clone, Copy)]
pub struct Standing {
    pub land: u32,
    pub points: u32,
    pub developed: u32,
    pub jobs: u32,
    pub happiness: u32,
}

/// Count each province once, even if several allies share other alliances.
pub struct Board {
    pub regions: [Standing; 20],
    pub total: u32,
    pub at_war: u32,
}

impl Game {
    pub fn can_choose_victory(&self) -> bool {
        self.now == crate::game::START && self.speed == 0 && self.victory.result.is_none()
    }

    pub fn victory_board(&self, w: &World) -> Board {
        let mut board = Board {
            regions: Default::default(),
            total: 0,
            at_war: 0,
        };
        for (p, place) in self.provinces.iter().zip(&w.places) {
            let region = &mut board.regions[p.owner];
            let points = 1 + u32::from(place.capital()) * CAPITAL_BONUS;
            board.total += points;
            region.points += points;
            region.land += 1;
            region.developed += u32::from(p.civic.market && p.civic.water);
            region.jobs += p.jobs;
            region.happiness += p.happiness;
        }
        for war in &self.diplomacy.wars {
            board.at_war |= (1 << war.attacker) | (1 << war.defender);
        }
        board
    }

    /// How much of a path is done, in percent.
    pub fn path_share(&self, board: &Board, r: usize, path: Path) -> u32 {
        let goals = self.goals(board, r, path);
        let part = |goal: &Goal| {
            if goal.met() {
                100
            } else if goal.binary {
                0
            } else {
                (goal.value as f32 * 100. / (goal.target as f32).max(1.)).clamp(0., 99.) as u32
            }
        };
        goals.iter().map(part).sum::<u32>() / (goals.len() as u32).max(1)
    }

    pub fn coalition(&self, r: usize) -> u32 {
        self.membership(r)
            .map_or(1 << r, |c| crate::game::bits(&c.members))
    }

    /// The two checks on research funding also apply to every night of work.
    pub fn science_ready(&self, r: usize) -> Result<(), String> {
        if self.diplomacy.enemies(r).next().is_some() {
            return Err(t!("victory.make_peace_work_program").into());
        }
        if !self
            .provinces
            .iter()
            .any(|p| p.owner == r && p.civic.market && p.civic.water)
        {
            return Err(t!("victory.complete_market_fountains_same").into());
        }
        Ok(())
    }

    pub fn science_check(&self) -> Result<&'static Stage, String> {
        if self.victory.result.is_some() || !self.victory.enabled(Science) {
            return Err(t!("victory.science_unavailable_campaign").into());
        }
        let r = self.region;
        let research = self.victory.progress[r].research;
        let stage = PROGRAM
            .get(research.completed)
            .ok_or(t!("victory.program_complete"))?;
        if research.funded {
            return Err(t!("victory.project_already_funded").into());
        }
        self.science_ready(r)?;
        if self.regions[r].gold < stage.gold || self.regions[r].power < stage.influence {
            return Err(t!("victory.save_enough_gold_influence").into());
        }
        Ok(stage)
    }
    pub(crate) fn fund_science(&mut self) -> Result<(), String> {
        let stage = self.science_check()?;
        self.pay((stage.gold, stage.influence))?;
        self.victory.progress[self.region].research.funded = true;
        self.note("star", t!("victory.funded", (stage.name)()), None);
        Ok(())
    }

    fn advance_science(&mut self, r: usize) -> bool {
        if !self.victory.progress[r].research.funded || self.science_ready(r).is_err() {
            return false;
        }
        let research = &mut self.victory.progress[r].research;
        let stage = &PROGRAM[research.completed];
        research.work += 1;
        if research.work < stage.nights {
            return false;
        }
        research.completed += 1;
        research.work = 0;
        research.funded = false;
        let done = research.completed == PROGRAM.len();
        if !done {
            self.whisper(
                "trophy",
                t!("victory.complete_fund_next_stage", (stage.name)()),
                None,
                &[r],
            );
        }
        done
    }

    pub fn goals(&self, board: &Board, r: usize, path: Path) -> Vec<Goal> {
        let d = &self.diplomacy;
        let stats = board.regions[r];
        let progress = &self.victory.progress[r];
        let others = (0..20).filter(|&b| b != r && board.regions[b].land > 0);
        let happiness = (stats.happiness / stats.land.max(1)) as u64;
        let peace = condition(t!("victory.at_peace"), board.at_war & (1 << r) == 0);
        match path {
            Diplomacy => vec![
                goal(
                    t!("victory.mutual_friends_30_both"),
                    others.clone().filter(|&b| d.mutual(r, b) >= FRIEND).count() as u64,
                    8,
                ),
                goal(
                    t!("victory.trade_pacts"),
                    others.filter(|&b| d.pact(r, b)).count() as u64,
                    4,
                ),
                peace,
            ],
            Commerce => vec![
                goal(t!("victory.foreign_goods_delivered"), progress.goods, 2000),
                goal(
                    t!("victory.distinct_trading_partners"),
                    progress.partners.count_ones() as u64,
                    4,
                ),
                peace,
            ],
            Culture => vec![
                goal(
                    t!("victory.devoted_governments_60_toward"),
                    others.filter(|&b| d.opinion[b][r] >= 60).count() as u64,
                    6,
                ),
                goal(t!("victory.average_happiness"), happiness, 75),
                condition(
                    t!("victory.cultural_exchange_policy"),
                    self.government(r).cards.contains(&Card::Exchange),
                ),
                peace,
            ],
            Prosperity => vec![
                goal(
                    t!("victory.provinces_market_fountains"),
                    stats.developed as u64,
                    stats.land as u64,
                ),
                goal(
                    t!("victory.average_employment"),
                    (stats.jobs / stats.land.max(1)) as u64,
                    85,
                ),
                goal(t!("victory.average_happiness"), happiness, 85),
                peace,
            ],
            Coalition => {
                let members = self.coalition(r);
                let points: u32 = board
                    .regions
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| members & (1 << i) != 0)
                    .map(|(_, region)| region.points)
                    .sum();
                vec![
                    goal(
                        t!("victory.members_including_you"),
                        members.count_ones() as u64,
                        3,
                    ),
                    goal(
                        t!("victory.combined_points_60"),
                        points as u64,
                        (board.total * 60).div_ceil(100) as u64,
                    ),
                    condition(
                        t!("victory.every_member_at_peace"),
                        board.at_war & members == 0,
                    ),
                ]
            }
            Dominance => vec![goal(
                t!("victory.sole_control_over_half"),
                stats.points as u64,
                (board.total / 2 + 1) as u64,
            )],
            Unification => vec![goal(
                t!("victory.provinces_held"),
                stats.land as u64,
                self.provinces.len() as u64,
            )],
            Science => vec![
                goal(
                    t!("victory.completed_stages"),
                    progress.research.completed as u64,
                    PROGRAM.len() as u64,
                ),
                goal(
                    t!("victory.province_market_fountains"),
                    stats.developed as u64,
                    1,
                ),
                peace,
            ],
            Score => vec![goal(
                t!("victory.world_score_vs_current"),
                self.score(r) as u64,
                self.ranking().first().map_or(0, |&b| self.score(b) as u64),
            )],
        }
    }

    fn award(&mut self, wins: Vec<Win>) {
        let result = ResultCard { at: self.now, wins };
        self.speed = 0;
        self.record("crown", result.summary(), None);
        self.victory.result = Some(result);
    }

    pub(crate) fn check_unification(&mut self) {
        if self.victory.result.is_none() {
            let r = self.provinces[0].owner;
            if self.provinces.iter().all(|p| p.owner == r) {
                self.award(vec![Win {
                    path: Unification,
                    regions: 1 << r,
                }]);
            }
        }
    }

    pub(crate) fn victory_midnight(&mut self, w: &World) {
        let board = self.victory_board(w);
        let mut wins = Vec::new();
        for r in 0..20 {
            if board.regions[r].land == 0 {
                continue;
            }
            for (i, (path, nights)) in TRACKS.into_iter().enumerate() {
                if !self.victory.enabled(path) {
                    continue;
                }
                let qualifies = self.goals(&board, r, path).iter().all(Goal::met);
                let members = if path == Coalition {
                    self.coalition(r)
                } else {
                    1 << r
                };
                let progress = &mut self.victory.progress[r];
                let streak = &mut progress.streaks[i];
                let prior = *streak;
                if path == Coalition {
                    if progress.coalition != members {
                        *streak = 0;
                    }
                    progress.coalition = if qualifies { members } else { 0 };
                }
                *streak = if qualifies { *streak + 1 } else { 0 };
                if *streak >= nights {
                    let win = Win {
                        path,
                        regions: members,
                    };
                    if !wins.contains(&win) {
                        wins.push(win);
                    }
                } else if *streak == 1 || *streak == 0 && prior > 0 {
                    let message = if qualifies {
                        format!(
                            "{} · {}",
                            path.title(),
                            t!("victory.first_qualifying_midnights", nights)
                        )
                    } else {
                        t!("victory.streak_ended_check_victory", path.title())
                    };
                    self.whisper("trophy", message, None, &[r]);
                }
            }
            if self.victory.enabled(Science) && self.advance_science(r) {
                wins.push(Win {
                    path: Science,
                    regions: 1 << r,
                });
            }
        }
        // Every same-night qualifier wins. Score is strictly a fallback.
        if wins.is_empty() && self.victory.enabled(Score) && self.now >= self.victory.deadline {
            let ranking = self.ranking();
            let best = self.score(ranking[0]);
            let regions = ranking
                .into_iter()
                .take_while(|&r| self.score(r) == best)
                .fold(0, |mask, r| mask | (1 << r));
            wins.push(Win {
                path: Score,
                regions,
            });
        }
        if !wins.is_empty() {
            self.award(wins);
        }
    }

    pub(crate) fn migrate_victory(&mut self, legacy: bool) -> Result<(), String> {
        if legacy {
            // No reliable delivery or streak history exists in earlier saves.
            self.victory = Victory {
                deadline: self.now / DAY * DAY + SEASON,
                ..Default::default()
            };
            self.check_unification();
        }
        let v = &self.victory;
        if v.deadline < DAY
            || v.deadline % DAY != 0
            || v.result.is_none() && (v.free_play || v.enabled(Score) && v.deadline <= self.now)
            || v.result.as_ref().is_some_and(|result| {
                result.at < 0
                    || result.at > self.now
                    || v.enabled(Score) && result.at > v.deadline
                    || !v.free_play && (result.at != self.now || self.speed != 0)
                    || result.wins.is_empty()
                    || result.wins.iter().any(|win| {
                        !v.enabled(win.path) || win.regions == 0 || win.regions & !REGION_MASK != 0
                    })
            })
        {
            return Err("Invalid campaign result or deadline".into());
        }
        for (r, p) in v.progress.iter().enumerate() {
            let research = p.research;
            if p.partners & (!REGION_MASK | (1 << r)) != 0
                || p.coalition & !REGION_MASK != 0
                || p.coalition != 0 && p.coalition & (1 << r) == 0
                || research.completed > PROGRAM.len()
                || !research.funded && research.work != 0
                || research.funded
                    && PROGRAM
                        .get(research.completed)
                        .is_none_or(|stage| research.work >= stage.nights)
                || v.result.is_none() && research.completed == PROGRAM.len()
                || TRACKS
                    .iter()
                    .zip(p.streaks)
                    .any(|(&(_, nights), n)| n > nights || n == nights && v.result.is_none())
            {
                return Err("Invalid victory progress".into());
            }
        }
        Ok(())
    }
}
