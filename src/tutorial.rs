//! The tutorials: small scenes that teach one part of the game each. A scene is a campaign like
//! any other, so everything in it works as it does in a real game. Its goals look only at the
//! state of that campaign, and the host decides with them how far a player has come. The browser
//! adds the arrows and the words, in `client/coach.rs`.
use crate::{
    camp::{Army, Kind, Task, count},
    diplomacy::FRIEND,
    game::{Game, Mission},
    geo::World,
    logistics::{Action, Audience, Payment},
    treaty::{Offer, PROPOSAL_MINUTES, Pledge, Proposal},
};

/// Every scene is about Umbria: two provinces in the middle of the map.
pub const REGION: usize = 9;
/// A friend who signs treaties, and another who asks for one.
pub const FRIENDS: [usize; 2] = [8, 10];
/// The player who sells iron in the scene about trade.
const SELLER: &str = "Giulia";
/// The provinces of the scenes: the capital, the other one, and the neighbor to attack or to
/// win over.
pub const HOME: &str = "PG";
pub const SECOND: &str = "TR";
pub const TARGET: &str = "RI";

/// What the capital works on in the scene about the economy, and what it should turn to.
const FOOD: usize = 0;
const IRON: usize = 4;
/// Infantry, armor and artillery of the scenes about troops, in the capital and in the second
/// province.
const CORPS: [Army; 2] = [[6, 2, 2, 0, 0], [2, 0, 0, 0, 0]];
/// Taxes that people can live with, in percent.
pub const FAIR: u32 = 25;

/// One step of a lesson, met or not in the state of its scene.
pub struct Goal {
    /// Minutes of the scene a second while the player waits for something. Otherwise the clock
    /// stands still, so nobody has to hurry.
    pub pace: i64,
    met: fn(&World, &Game) -> bool,
}
fn act(met: fn(&World, &Game) -> bool) -> Goal {
    Goal { pace: 0, met }
}
fn wait(pace: i64, met: fn(&World, &Game) -> bool) -> Goal {
    Goal { pace, met }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lesson {
    Build,
    Troops,
    Attack,
    Economy,
    Trade,
    Happiness,
    Government,
    Diplomacy,
}
/// In the order in which the cards show them.
pub const LESSONS: [Lesson; 8] = [
    Lesson::Build,
    Lesson::Troops,
    Lesson::Attack,
    Lesson::Economy,
    Lesson::Trade,
    Lesson::Happiness,
    Lesson::Government,
    Lesson::Diplomacy,
];

impl Lesson {
    /// The name in addresses and in the database.
    pub fn code(self) -> &'static str {
        match self {
            Self::Build => "build",
            Self::Troops => "troops",
            Self::Attack => "attack",
            Self::Economy => "economy",
            Self::Trade => "trade",
            Self::Happiness => "happiness",
            Self::Government => "government",
            Self::Diplomacy => "diplomacy",
        }
    }
    pub fn find(code: &str) -> Option<Self> {
        LESSONS.into_iter().find(|l| l.code() == code)
    }
    pub fn title(self) -> &'static str {
        match self {
            Self::Build => t!("tutorial.build"),
            Self::Troops => t!("tutorial.troops"),
            Self::Attack => t!("tutorial.attack"),
            Self::Economy => t!("tutorial.economy"),
            Self::Trade => t!("tutorial.trade"),
            Self::Happiness => t!("tutorial.happiness"),
            Self::Government => t!("tutorial.government"),
            Self::Diplomacy => t!("tutorial.diplomacy"),
        }
    }
    /// What the player learns, in one line.
    pub fn line(self) -> &'static str {
        match self {
            Self::Build => t!("tutorial.build_line"),
            Self::Troops => t!("tutorial.troops_line"),
            Self::Attack => t!("tutorial.attack_line"),
            Self::Economy => t!("tutorial.economy_line"),
            Self::Trade => t!("tutorial.trade_line"),
            Self::Happiness => t!("tutorial.happiness_line"),
            Self::Government => t!("tutorial.government_line"),
            Self::Diplomacy => t!("tutorial.diplomacy_line"),
        }
    }
    /// The first card of the lesson: what it is about.
    pub fn about(self) -> &'static str {
        match self {
            Self::Build => t!("tutorial.build_about"),
            Self::Troops => t!("tutorial.troops_about"),
            Self::Attack => t!("tutorial.attack_about"),
            Self::Economy => t!("tutorial.economy_about"),
            Self::Trade => t!("tutorial.trade_about"),
            Self::Happiness => t!("tutorial.happiness_about"),
            Self::Government => t!("tutorial.government_about"),
            Self::Diplomacy => t!("tutorial.diplomacy_about"),
        }
    }
    /// What a goal asks for, and why.
    pub fn step(self, goal: usize) -> (&'static str, &'static str) {
        match (self, goal) {
            (Self::Build, 0) => (t!("tutorial.build_1"), t!("tutorial.build_1_why")),
            (Self::Build, 1) => (t!("tutorial.build_2"), t!("tutorial.build_2_why")),
            (Self::Build, _) => (t!("tutorial.build_3"), t!("tutorial.build_3_why")),
            (Self::Troops, 0) => (t!("tutorial.troops_1"), t!("tutorial.troops_1_why")),
            (Self::Troops, 1) => (t!("tutorial.troops_2"), t!("tutorial.troops_2_why")),
            (Self::Troops, 2) => (t!("tutorial.troops_3"), t!("tutorial.troops_3_why")),
            (Self::Troops, _) => (t!("tutorial.troops_4"), t!("tutorial.troops_4_why")),
            (Self::Attack, 0) => (t!("tutorial.attack_1"), t!("tutorial.attack_1_why")),
            (Self::Attack, 1) => (t!("tutorial.attack_2"), t!("tutorial.attack_2_why")),
            (Self::Attack, _) => (t!("tutorial.attack_3"), t!("tutorial.attack_3_why")),
            (Self::Economy, 0) => (t!("tutorial.economy_1"), t!("tutorial.economy_1_why")),
            (Self::Economy, 1) => (t!("tutorial.economy_2"), t!("tutorial.economy_2_why")),
            (Self::Economy, _) => (t!("tutorial.economy_3"), t!("tutorial.economy_3_why")),
            (Self::Trade, 0) => (t!("tutorial.trade_1"), t!("tutorial.trade_1_why")),
            (Self::Trade, 1) => (t!("tutorial.trade_2"), t!("tutorial.trade_2_why")),
            (Self::Trade, _) => (t!("tutorial.trade_3"), t!("tutorial.trade_3_why")),
            (Self::Happiness, 0) => (t!("tutorial.happiness_1"), t!("tutorial.happiness_1_why")),
            (Self::Happiness, 1) => (t!("tutorial.happiness_2"), t!("tutorial.happiness_2_why")),
            (Self::Happiness, _) => (t!("tutorial.happiness_3"), t!("tutorial.happiness_3_why")),
            (Self::Government, 0) => (t!("tutorial.government_1"), t!("tutorial.government_1_why")),
            (Self::Government, 1) => (t!("tutorial.government_2"), t!("tutorial.government_2_why")),
            (Self::Government, _) => (t!("tutorial.government_3"), t!("tutorial.government_3_why")),
            (Self::Diplomacy, 0) => (t!("tutorial.diplomacy_1"), t!("tutorial.diplomacy_1_why")),
            (Self::Diplomacy, _) => (t!("tutorial.diplomacy_2"), t!("tutorial.diplomacy_2_why")),
        }
    }
    /// What to remember, on the last card.
    pub fn moral(self) -> &'static str {
        match self {
            Self::Build => t!("tutorial.build_end"),
            Self::Troops => t!("tutorial.troops_end"),
            Self::Attack => t!("tutorial.attack_end"),
            Self::Economy => t!("tutorial.economy_end"),
            Self::Trade => t!("tutorial.trade_end"),
            Self::Happiness => t!("tutorial.happiness_end"),
            Self::Government => t!("tutorial.government_end"),
            Self::Diplomacy => t!("tutorial.diplomacy_end"),
        }
    }
    /// The picture of its card, from the icons of the website.
    pub fn icon(self) -> &'static str {
        match self {
            Self::Build => "hammer",
            Self::Troops => "shield",
            Self::Attack => "swords",
            Self::Economy => "chart",
            Self::Trade => "goods",
            Self::Happiness => "heart",
            Self::Government => "crown",
            Self::Diplomacy => "hands",
        }
    }
    /// The province that a goal is about, for the camera.
    pub fn place(self, goal: usize) -> &'static str {
        match (self, goal) {
            (Self::Troops, 2..) | (Self::Attack, 0) | (Self::Happiness, _) => SECOND,
            (Self::Attack, _) | (Self::Government, 1..) => TARGET,
            _ => HOME,
        }
    }
    /// The campaign that the lesson begins with.
    pub fn scene(self, w: &World, player: &str) -> Result<Game, String> {
        let mut g = Game::new(w, REGION);
        g.seat(REGION, player, true)?;
        let [home, second, target] = [HOME, SECOND, TARGET].map(|code| w.id(code));
        match self {
            // Perugia still has everything to build.
            Self::Build => g.camps[home].plots = Default::default(),
            Self::Troops => {
                for (i, army) in [home, second].into_iter().zip(CORPS) {
                    g.set_army(i, army)
                }
            }
            Self::Attack => {
                g.set_army(second, [14, 6, 6, 0, 0]);
                g.set_army(target, [2, 0, 0, 0, 0])
            }
            // Food runs out tonight, and two workers have nothing to do.
            Self::Economy => {
                let c = &mut g.camps[home];
                c.stores[FOOD] = 40 * 5;
                c.assigned = [0, 1, 1, 2]
            }
            // Another player has iron for sale.
            Self::Trade => {
                g.network.regions[REGION].reserve[IRON] = 6;
                g.seat(FRIENDS[0], SELLER, false)?;
                g.region = FRIENDS[0];
                let iron = Action::Post {
                    province: g.capital(g.region),
                    wanted: false,
                    good: IRON,
                    qty: 40,
                    price: Payment {
                        good: None,
                        amount: 240,
                    },
                    audience: Audience::Market,
                };
                g.trade_order(w, iron)?;
                g.region = REGION
            }
            // Terni pays too much tax. The usual start already has it so.
            Self::Happiness => (),
            Self::Government => g.regions[REGION].power = 200,
            Self::Diplomacy => {
                for b in FRIENDS {
                    g.diplomacy.opinion[REGION][b] = FRIEND + 15;
                    g.diplomacy.opinion[b][REGION] = FRIEND + 15
                }
                g.diplomacy.proposals.push(Proposal {
                    id: 0,
                    from: FRIENDS[1],
                    offer: Offer {
                        to: REGION,
                        pledges: vec![Pledge::NonAggression],
                        ..Default::default()
                    },
                    at: g.now,
                    until: g.now + PROPOSAL_MINUTES,
                });
                g.diplomacy.next_proposal = 1
            }
        }
        // The history belongs to the lesson, not to how its scene was made.
        g.log.clear();
        Ok(g)
    }
    pub fn goals(self) -> Vec<Goal> {
        match self {
            Self::Build => vec![
                act(|w, g| works(w, g) > 0),
                wait(9, |w, g| finished(w, g) > 0),
                act(|w, g| works(w, g) > 1),
            ],
            Self::Troops => vec![
                act(|_, g| recruits(g) || soldiers(g) > corps()),
                wait(6, |_, g| soldiers(g) > corps()),
                act(|w, g| marches(w, g, Mission::Transfer, SECOND) || moved(w, g)),
                wait(25, moved),
            ],
            Self::Attack => vec![
                act(|w, g| marches(w, g, Mission::Attack, TARGET) || besieged(w, g)),
                wait(20, besieged),
                wait(30, |w, g| g.provinces[w.id(TARGET)].owner == REGION),
            ],
            Self::Economy => vec![
                act(|w, g| g.product(w, w.id(HOME)) == FOOD),
                act(|w, g| g.camps[w.id(HOME)].idle() == 0),
                wait(40, |w, g| {
                    g.product(w, w.id(HOME)) == FOOD && g.setup_left(w.id(HOME)) == 0
                }),
            ],
            Self::Trade => vec![
                act(|_, g| bought(g)),
                act(|_, g| moved_goods(g)),
                act(|_, g| offers(g)),
            ],
            Self::Happiness => vec![
                act(|w, g| g.provinces[w.id(SECOND)].taxes <= FAIR),
                act(|_, g| fountains(g, true)),
                wait(40, |_, g| fountains(g, false)),
            ],
            Self::Government => vec![
                act(|_, g| !g.government(REGION).cards.is_empty()),
                act(|_, g| envoys(g) || esteem(g) > 0),
                wait(20, |_, g| esteem(g) > 0),
            ],
            Self::Diplomacy => vec![
                act(|_, g| g.diplomacy.pact(REGION, FRIENDS[0])),
                act(|_, g| g.diplomacy.pending(FRIENDS[1], REGION).is_none()),
            ],
        }
    }
    /// How many goals are met, in their order, counting on from those that were met before.
    /// What a player has reached stays reached, even when it is torn down again.
    pub fn reached(self, w: &World, g: &Game, before: usize) -> usize {
        let rest = self.goals().into_iter().skip(before);
        before + rest.take_while(|goal| (goal.met)(w, g)).count()
    }
    /// Minutes of the scene a second while the player is at a goal.
    pub fn pace(self, goal: usize) -> i64 {
        self.goals().get(goal).map_or(0, |goal| goal.pace)
    }
}

fn own(g: &Game) -> impl Iterator<Item = usize> + '_ {
    (0..g.provinces.len()).filter(|&i| g.provinces[i].owner == REGION)
}
/// Buildings at the intersections of the player that stand.
fn finished(w: &World, g: &Game) -> usize {
    let areas = own(g).flat_map(|i| &w.places[i].areas);
    let placed = areas.filter(|&&a| w.junction(a));
    placed.map(|&a| g.sites_at(w, a).len()).sum()
}
/// The same with those under construction.
fn works(w: &World, g: &Game) -> usize {
    let under_way = |i: usize| {
        let civic = &g.provinces[i].civic;
        let nodes = w.places[i].areas.iter().filter(|&&a| w.junction(a));
        let jobs = nodes.filter(|a| g.network.nodes.get(a).is_some_and(|n| n.job.is_some()));
        let queue = g.camps[i].queue.iter();
        jobs.count()
            + queue.filter(|j| matches!(j.task, Task::Build(..))).count()
            + [civic.market_end, civic.water_end].iter().flatten().count()
    };
    finished(w, g) + own(g).map(under_way).sum::<usize>()
}
/// Fountains that run, or that at least somebody works on.
fn fountains(g: &Game, begun: bool) -> bool {
    let mut civic = own(g).map(|i| &g.provinces[i].civic);
    civic.any(|c| c.water || begun && c.water_end.is_some())
}
fn corps() -> u32 {
    CORPS.map(count).iter().sum()
}
fn soldiers(g: &Game) -> u32 {
    let marching = g.orders.iter().filter(|o| o.region == REGION);
    own(g).map(|i| count(g.camps[i].army)).sum::<u32>()
        + marching.map(|o| count(o.army)).sum::<u32>()
}
fn recruits(g: &Game) -> bool {
    let train = |t: Task| matches!(t, Task::Train(_) | Task::Special(_));
    own(g).any(|i| g.camps[i].queue.iter().any(|j| train(j.task)))
}
fn marches(w: &World, g: &Game, kind: Mission, to: &str) -> bool {
    let to = w.id(to);
    let mut orders = g.orders.iter();
    orders.any(|o| o.region == REGION && o.kind == kind && o.to == to)
}
fn moved(w: &World, g: &Game) -> bool {
    count(g.camps[w.id(SECOND)].army) > count(CORPS[1])
}
fn besieged(w: &World, g: &Game) -> bool {
    let i = w.id(TARGET);
    g.siege(i, REGION).is_some() || g.provinces[i].owner == REGION
}
fn bought(g: &Game) -> bool {
    let mut loads = g.network.commerce.loads.iter();
    loads.any(|l| l.terms.receiver == REGION)
}
fn moved_goods(g: &Game) -> bool {
    let mut cargo = g.trade.shipments.iter();
    cargo.any(|s| s.deal.region == REGION && s.deal.domestic())
}
fn offers(g: &Game) -> bool {
    let mut listings = g.network.commerce.listings.iter();
    listings.any(|l| l.owner == REGION && !l.wanted)
}
fn envoys(g: &Game) -> bool {
    let mut orders = g.orders.iter();
    orders.any(|o| o.region == REGION && !o.kind.armed())
}
/// The best reputation that the player has gained abroad.
fn esteem(g: &Game) -> u32 {
    let abroad = g.provinces.iter().filter(|p| p.owner != REGION);
    abroad.map(|p| p.influence[REGION]).max().unwrap_or(0)
}
/// The slot of the barracks that trains the infantry of the lesson about troops.
pub fn barracks(w: &World, g: &Game) -> Option<usize> {
    g.camps[w.id(HOME)].slot(Kind::Barracks)
}
