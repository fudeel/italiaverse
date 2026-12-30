//! Rules shared by the authoritative Rust host and WebAssembly order previews.
use crate::camp::{Army, Camp, Levels, Task, count, resize};
use crate::geo::{REGIONS, World, distance};
pub use crate::language::number;
use crate::setup::Setup;
use crate::victory::Victory;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Serialize, Deserialize, Debug, PartialEq)]
pub struct Rules {
    /// Reputation at which a province joins a government without a war. Campaigns from before
    /// reputation decided this saved 75 as `threshold`.
    #[serde(rename = "joins_at", default = "full_reputation")]
    pub threshold: u32,
    pub defense_pct: u32,
    pub travel_pct: u32,
    pub revenue_pct: u32,
    pub influence_daily: i64,
}
fn full_reputation() -> u32 {
    100
}
impl Default for Rules {
    fn default() -> Self {
        Self {
            threshold: full_reputation(),
            defense_pct: 100,
            travel_pct: 100,
            revenue_pct: 100,
            influence_daily: 5,
        }
    }
}
impl Rules {
    pub fn travel(self, mission: Mission, w: &World, from: usize, to: usize) -> i64 {
        (mission.duration(w, from, to) * self.travel_pct as i64 / 100).max(1)
    }
    /// Marches follow roads between local areas. Unit types adjust this in `march_minutes`.
    pub fn marching(self, trip: &crate::shipping::Trip) -> i64 {
        ((60 + 4 * trip.km as i64) * self.travel_pct as i64 / 100).max(1)
    }
}
pub const START: i64 = 480;
fn start() -> i64 {
    START
}
pub const SAVE_VERSION: u32 = 12;
/// Specialists join only after their research.
pub const START_ARMY: Army = [5, 5, 5, 0, 0];
pub const START_WORKERS: u32 = 12;
pub const MAX_POPULATION: u32 = 10;

/// Existing campaigns keep their original headcounts, orders and economic rules.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scale {
    #[default]
    Legacy,
    Units,
}
impl Scale {
    pub fn population_limit(self) -> u32 {
        match self {
            Self::Units => MAX_POPULATION,
            Self::Legacy => 100_000_000,
        }
    }
    pub fn mission_cost(self, mission: Mission, men: u32) -> (i64, i64) {
        if self == Self::Units && mission == Mission::Attack {
            let cost = crate::catalog::item("attack");
            (cost.gold + cost.per_unit * i64::from(men), 0)
        } else {
            mission.cost(men)
        }
    }
}
/// Events kept in the shared history. Each player sees the public ones and their own.
pub const LOG: usize = 400;
pub const MAX_MEN: u32 = 10_000_000;
pub const MAX_FUNDS: i64 = 1_000_000_000;
type Outcome = Result<(), String>;
fn check(ok: bool, msg: &str) -> Outcome {
    if ok { Ok(()) } else { Err(msg.into()) }
}
pub(crate) fn check_rules(rules: &Rules) -> Outcome {
    check(
        (1..=100).contains(&rules.threshold)
            && rules.defense_pct <= 500
            && rules.travel_pct <= 1000
            && rules.revenue_pct <= 1000
            && (0..=10000).contains(&rules.influence_daily),
        t!("game.settings_outside_simulation_limits"),
    )
}

#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Province {
    pub owner: usize,
    #[serde(default)]
    pub civic: crate::field::Civic,
    pub population: u32,
    pub troops: u32,
    pub jobs: u32,
    pub happiness: u32,
    pub taxes: u32,
    pub wealth: u32,
    pub influence: [u32; 20],
    /// How far the people trust their own government, from 0 to 100.
    #[serde(default)]
    pub trust: u32,
    /// How often their government invested in counter-espionage here.
    #[serde(default)]
    pub guard: u32,
    /// The days of the last meeting with the people and of the last aid.
    #[serde(default)]
    pub cared: [Option<i64>; 2],
    /// Who may cross the province, apart from what the treaties say.
    #[serde(default)]
    pub border: crate::borders::Border,
    /// In a player's world, what the host tells instead of a mood and a wealth that are secret.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub veil: Option<crate::books::Veil>,
}
impl Province {
    pub(crate) fn revenue(&self, scale: Scale) -> i64 {
        let residents =
            i64::from(self.population) * if scale == Scale::Units { 100_000 } else { 1 };
        residents * self.taxes as i64 * self.jobs as i64 * self.wealth as i64 / 1_000_000_000
    }
    /// Hardship and the campaign points of a foreign government, less the trust of the people in
    /// their own. `Game::reputation` caps it at 100.
    pub fn support(&self, r: usize) -> u32 {
        (self.hardship() + self.influence[r]).saturating_sub(self.loyalty())
    }
    pub fn target(&self) -> u32 {
        self.target_with(0)
    }
    /// The happiness target with the owner's policies.
    pub fn target_with(&self, bonus: u32) -> u32 {
        (30 + bonus + self.jobs / 2 + self.wealth / 3 + if self.civic.water { 8 } else { 0 })
            .saturating_sub(self.taxes)
            .min(100)
    }
    pub(crate) fn day(&mut self, bonus: u32) {
        self.happiness = approach(self.happiness, self.target_with(bonus));
        if self.taxes > 55 {
            self.jobs = self.jobs.saturating_sub(1)
        } else if self.taxes < 20 {
            self.jobs = (self.jobs + 1).min(100)
        }
        self.wealth = approach(self.wealth, (self.jobs + self.happiness) / 2);
    }
}
fn approach(v: u32, goal: u32) -> u32 {
    match v.cmp(&goal) {
        std::cmp::Ordering::Less => v + 1,
        std::cmp::Ordering::Greater => v - 1,
        _ => v,
    }
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Region {
    pub gold: i64,
    pub power: i64,
}
#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
pub enum Mission {
    Attack,
    Transfer,
    Diplomacy,
    Propaganda,
    Aid,
}
impl Mission {
    pub fn title(self) -> &'static str {
        match self {
            Self::Attack => t!("mission.attack"),
            Self::Transfer => t!("mission.transfer"),
            Self::Diplomacy => t!("mission.diplomacy"),
            Self::Propaganda => t!("mission.propaganda"),
            Self::Aid => t!("mission.aid"),
        }
    }
    pub fn armed(self) -> bool {
        matches!(self, Self::Attack | Self::Transfer)
    }
    pub fn icon(self) -> &'static str {
        match self {
            Self::Attack | Self::Transfer => "swords",
            Self::Diplomacy => "scroll",
            Self::Propaganda => "horn",
            Self::Aid => "coins",
        }
    }
    pub fn cost(self, men: u32) -> (i64, i64) {
        match self {
            Self::Attack => (crate::catalog::item("attack").gold + men as i64 / 100, 0),
            Self::Transfer => (0, 0),
            Self::Diplomacy => crate::catalog::item("diplomacy").cost(),
            Self::Propaganda => crate::catalog::item("propaganda").cost(),
            Self::Aid => crate::catalog::item("aid").cost(),
        }
    }
    pub fn duration(self, w: &World, from: usize, to: usize) -> i64 {
        let d = distance(w.places[from].seat, w.places[to].seat);
        60 + (d * if self.armed() { 5. } else { 3. }).round() as i64
    }
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Order {
    /// Names the order while it is under way.
    #[serde(default)]
    pub id: u32,
    pub region: usize,
    #[serde(default)]
    pub defender: Option<usize>,
    pub from: usize,
    pub to: usize,
    pub kind: Mission,
    pub men: u32,
    #[serde(default, deserialize_with = "crate::camp::roll_call")]
    pub army: Army,
    pub start: i64,
    pub end: i64,
    /// Explicit point order. A city attack may also end its travel at a border junction.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub junction: Option<usize>,
    /// Road itinerary of an armed march. Envoys travel directly.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub trip: Option<crate::shipping::Trip>,
    /// They were guests where they set out, so they can only go back as guests.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub lodged: bool,
    /// Where the troops go once they are done here.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub then: Vec<crate::chain::Step>,
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Event {
    pub at: i64,
    pub icon: String,
    pub message: String,
    pub place: Option<usize>,
    /// Original trading regions can identify their receipts even if the warehouse changes hands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub receipt: Option<[usize; 2]>,
    /// Governments notified of this event, one bit each.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub to: u32,
    /// Governments allowed to see the event, one bit each. Zero makes it public.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub only: u32,
}
fn is_zero(v: &u32) -> bool {
    *v == 0
}
pub fn bits(regions: &[usize]) -> u32 {
    regions.iter().fold(0, |m, &r| m | 1 << r)
}
impl Event {
    pub fn visible(&self, r: usize) -> bool {
        self.only == 0 || self.only & 1 << r != 0
    }
    pub fn notifies(&self, r: usize) -> bool {
        self.to & 1 << r != 0
    }
}
#[derive(Clone, Serialize, Deserialize, Debug, PartialEq)]
pub struct Game {
    #[serde(default)]
    pub network: crate::network::Network,
    #[serde(default)]
    pub scale: Scale,
    #[serde(default)]
    pub victory: crate::victory::Victory,
    #[serde(default)]
    pub diplomacy: crate::diplomacy::Diplomacy,
    #[serde(default)]
    pub trade: crate::economy::Trade,
    #[serde(default)]
    pub camps: Vec<Camp>,
    #[serde(default = "initial_levels")]
    pub levels: [Levels; 20],
    #[serde(default)]
    pub rules: Rules,
    /// Seed of the weather. Zero is a campaign without weather, always clear.
    #[serde(default)]
    pub climate: u32,
    /// The real weather, for a campaign in real time that follows it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub report: Option<crate::weather::Report>,
    #[serde(default)]
    pub parties: Vec<crate::field::Party>,
    #[serde(default = "crate::politics::governments")]
    pub governments: Vec<crate::politics::Government>,
    #[serde(default)]
    pub treasury: crate::treasury::Treasury,
    /// The province each government rules from.
    #[serde(default)]
    pub capitals: Vec<crate::capital::Seat>,
    /// Regions commanded by people. Every other region is run by the AI.
    #[serde(default)]
    pub players: Vec<crate::lobby::Seat>,
    /// Private messages between players, oldest first. A player's view holds only their own.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub messages: Vec<crate::messages::Message>,
    pub version: u32,
    pub region: usize,
    pub now: i64,
    /// The date at minute zero. Older campaigns begin on 1 January 2026.
    #[serde(default)]
    pub epoch: i64,
    /// The minute the campaign began, on its first day.
    #[serde(default = "start")]
    pub began: i64,
    pub speed: u32,
    pub provinces: Vec<Province>,
    pub regions: Vec<Region>,
    pub orders: Vec<Order>,
    /// Battles and occupations under way, in the order they began.
    #[serde(default)]
    pub sieges: Vec<crate::siege::Siege>,
    /// The days without war at the start, and who broke them.
    #[serde(default)]
    pub peace: crate::peace::Peace,
    /// Governments that are neutral, or were once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub neutrals: Vec<crate::neutrality::Neutral>,
    /// Ports and the siege ships at sea.
    #[serde(default)]
    pub harbors: crate::harbor::Harbors,
    /// Garrison troops of each region that a player's map leaves out. The host keeps none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unseen: Vec<u32>,
    /// Profit and loss of others that a player may read. The host keeps none.
    #[serde(default, skip_serializing_if = "crate::books::Books::is_empty")]
    pub books: crate::books::Books,
    pub log: Vec<Event>,
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub enum Command {
    Study(String),
    UpgradeUnit(usize, usize, u8),
    InvestTech(String, i64, i64),
    Spy(usize, crate::espionage::Operation),
    TrainSpy,
    /// Send a spy to stay in a province and watch one side of it.
    PostSpy(usize, crate::espionage::Focus),
    /// Let the spy in a province watch another side of it.
    Refocus(usize, crate::espionage::Focus),
    RecallSpy(usize),
    Rush(usize, u32),
    Junction(crate::network::RoadOrder),
    Harbor(crate::harbor::Action),
    CoalitionOrder(crate::coalitions::Action),
    Trade(crate::logistics::Action),
    /// Before starting the clock, optionally focus on a single victory type.
    VictoryFocus(Option<crate::victory::Path>),
    /// Fund the next civilian research project for the commanding region.
    FundScience,
    /// The host can keep playing after the official result.
    FreePlay,
    ForeignPolicy(usize, crate::diplomacy::Policy),
    /// Declare war with the best casus belli available, or as a surprise.
    Declare(usize),
    /// Become neutral, open or close the roads of a neutral country, or give neutrality up.
    Neutrality(crate::neutrality::Action),
    /// Offer a deal. A player answers later, an AI government at once.
    Propose(crate::treaty::Offer),
    Answer(u32, bool),
    Retract(u32),
    /// Write to another player. It costs gold and the next one waits for the answer.
    Message {
        to: usize,
        text: String,
    },
    /// The messages of this player are on the screen now.
    ReadMessages(usize),
    /// Change the form of government and the policy cards together.
    Reform(crate::politics::Form, Vec<crate::politics::Card>),
    /// Spend political points on these talents, one point each, in this order.
    Talents(Vec<String>),
    /// Both together: the whole draft of the government screen.
    Govern(
        crate::politics::Form,
        Vec<crate::politics::Card>,
        Vec<String>,
    ),
    /// Take every talent back and begin again without points.
    ResetTalents,
    /// Rule from another province.
    Capital(usize),
    /// Take command of a free region in an online game.
    Join {
        region: usize,
        name: String,
    },
    /// Ask a government for passage through some of its local areas.
    Passage(usize, Vec<usize>),
    Exchange(crate::economy::Deal, i64, bool),
    EndRoute(u32),
    LocalSupply(usize, usize),
    /// Turn a province to another good.
    Produce(usize, usize),
    Workers {
        from: usize,
        to: usize,
        source: usize,
        role: usize,
        amount: u32,
    },
    Deploy(usize, Option<crate::field::Post>),
    Civic(usize, crate::field::Project),
    ChangeCivic(usize, crate::field::Project, i64, bool),
    Configure(Rules),
    Speed(u32),
    Advance(i64),
    AwaitShipment(u32),
    Next,
    Switch(usize),
    Reset(usize),
    Assign(usize, usize, bool),
    Rally(usize, Option<usize>),
    Queue(usize, Task),
    Cancel(usize, usize),
    CancelJob(usize, u32),
    ClearPlot(usize, usize),
    March {
        from: usize,
        to: usize,
        kind: Mission,
        #[serde(deserialize_with = "crate::camp::roll_call")]
        army: Army,
        /// Cross closed areas anyway. Their owners turn hostile at dispatch.
        #[serde(default)]
        trespass: bool,
    },
    /// Stop a marching column at the nearest place it may stand, or call envoys back.
    Halt(u32),
    /// Send a marching column to another local area.
    Redirect {
        id: u32,
        to: usize,
        attack: bool,
        #[serde(default)]
        trespass: bool,
    },
    /// Every garrison and every column at rest marches to one local area.
    Gather(usize),
    /// Lift the siege of a province.
    LiftSiege(usize),
    /// The whole list of what a column does after its order. Empty ends the chain.
    Then(u32, Vec<crate::chain::Step>),
    /// The same for the troops besieging a province.
    ThenSiege(usize, Vec<crate::chain::Step>),
    /// Turn travelling workers around.
    Recall {
        from: usize,
        to: usize,
        end: i64,
    },
    Invest(usize),
    Tax(usize, u32),
    /// One tax rate in every province of the commanding region.
    TaxRegion(u32),
    /// Win the trust of a province of one's own, or guard it against spies.
    Care(usize, crate::trust::Care),
    /// Open or close the border of a province to other governments.
    Border(crate::borders::Action),
    Send {
        from: usize,
        to: usize,
        kind: Mission,
        men: u32,
    },
    Edit {
        target: usize,
        owner: usize,
        population: u32,
        troops: u32,
        /// These four stay as they are without a number, for whoever cannot read them.
        #[serde(default)]
        jobs: Option<u32>,
        #[serde(default)]
        happiness: Option<u32>,
        #[serde(default)]
        taxes: Option<u32>,
        #[serde(default)]
        wealth: Option<u32>,
        support: u32,
        whole: bool,
    },
    Funds {
        region: usize,
        gold: i64,
        power: i64,
    },
    /// An administrator changes a region or a province, or sends gifts and notices.
    Steward(crate::steward::Order),
}
fn initial_levels() -> [Levels; 20] {
    [[1; 3]; 20]
}

/// Allocate each region's reserves once, before anyone chooses a seat. Keep the
/// cursor moving between branches so no two garrisons differ by more than one.
fn starting_camps(w: &World, army: Army, crew: u32) -> Vec<Camp> {
    let mut camps: Vec<_> = w.places.iter().map(|p| Camp::new(0, p.capital())).collect();
    for r in 0..REGIONS.len() {
        let mut ids: Vec<_> = (0..w.places.len())
            .filter(|&i| w.places[i].region == r)
            .collect();
        ids.sort_by_key(|&i| (!w.places[i].capital(), &w.places[i].code));
        let mut towns = ids.iter().cycle();
        for (branch, units) in army.into_iter().enumerate() {
            for &i in towns.by_ref().take(units as usize) {
                camps[i].army[branch] += 1;
            }
        }
        let n = ids.len() as u32;
        for (rank, i) in ids.into_iter().enumerate() {
            let workers = crew / n + u32::from((rank as u32) < crew % n);
            let c = &mut camps[i];
            c.workers = workers;
            // A builder first, then one free worker. Larger crews staff local production.
            c.assigned = [0, 0, 0, u32::from(workers > 0)];
            for k in 0..workers.saturating_sub(2) {
                c.assigned[k as usize % 4] += 1;
            }
        }
    }
    camps
}

impl Game {
    /// The default campaign, without its weather and without its opening peace.
    pub fn new(w: &World, r: usize) -> Self {
        let setup = Setup {
            peace: 0,
            ..Default::default()
        };
        Self::found(w, r, &setup)
    }
    pub(crate) fn found(w: &World, r: usize, setup: &Setup) -> Self {
        let mut camps = starting_camps(w, setup.troops(), setup.workers);
        for c in &mut camps {
            c.product_from = START;
            for (store, units) in c.stores.iter_mut().zip(setup.goods) {
                *store = units * 5;
            }
        }
        let provinces: Vec<Province> = w
            .places
            .iter()
            .enumerate()
            .map(|(i, p)| {
                let n = i as u32 * 37;
                let mut province = Province {
                    owner: p.region,
                    civic: Default::default(),
                    population: if p.capital() { 7 + n % 3 } else { 2 + n % 4 },
                    troops: count(camps[i].army),
                    jobs: 48 + n % 43,
                    happiness: 42 + n % 47,
                    taxes: 16 + n % 21,
                    wealth: 40 + n % 51,
                    influence: [0; 20],
                    trust: 0,
                    guard: 0,
                    cared: [None; 2],
                    border: Default::default(),
                    veil: None,
                };
                match p.code.as_str() {
                    "RM" => {
                        province.population = MAX_POPULATION;
                        province.happiness = 78;
                        province.taxes = 22;
                        province.jobs = 84;
                        province.wealth = 76
                    }
                    "TR" => {
                        province.jobs = 32;
                        province.happiness = 29;
                        province.taxes = 56;
                        province.wealth = 31
                    }
                    _ => {}
                }
                province
            })
            .collect();
        let mut g = Self {
            network: Default::default(),
            scale: Scale::Units,
            victory: Victory {
                focus: setup.focus,
                deadline: setup.season * 1440,
                ..Default::default()
            },
            rules: setup.rules,
            climate: 0,
            report: None,
            version: SAVE_VERSION,
            diplomacy: Default::default(),
            trade: Default::default(),
            parties: vec![],
            governments: crate::politics::governments(),
            treasury: Default::default(),
            capitals: crate::capital::historic(w),
            players: vec![],
            messages: vec![],
            camps,
            levels: initial_levels(),
            region: r,
            now: START,
            epoch: 0,
            began: START,
            speed: 0,
            provinces,
            regions: vec![
                Region {
                    gold: setup.gold,
                    power: setup.power
                };
                20
            ],
            orders: vec![],
            sieges: vec![],
            peace: crate::peace::Peace {
                until: if setup.peace > 0 {
                    START + setup.peace * 1440
                } else {
                    0
                },
                broken: vec![],
            },
            neutrals: vec![],
            harbors: Default::default(),
            unseen: vec![],
            books: Default::default(),
            log: vec![],
        };
        for d in &mut g.network.regions {
            d.tokens = setup.tokens;
            d.reserve[3..].copy_from_slice(&setup.goods[3..]);
        }
        g.found_ports(w);
        g.record(
            "flag",
            format!(
                "{} · {}",
                t!("game.campaign_started"),
                t!(
                    "game.units_workers_per_region",
                    count(setup.troops()),
                    setup.workers
                )
            ),
            None,
        );
        g
    }
    /// The capital of the commanding region.
    pub fn home(&self, _: &World) -> usize {
        self.capital(self.region)
    }
    pub fn owns(&self, id: usize) -> bool {
        self.provinces
            .get(id)
            .is_some_and(|p| p.owner == self.region)
    }
    /// Gold a region gains or loses at the next midnight, from its ledger.
    pub fn income(&self, r: usize) -> i64 {
        self.budget(r).total()
    }
    /// The happiness target of a province under its owner's policies.
    pub fn target(&self, i: usize) -> u32 {
        self.provinces[i].target_with(self.morale_bonus(i))
    }
    pub fn record(&mut self, icon: &str, message: String, place: Option<usize>) {
        self.record_event(icon, message, place, None);
    }
    pub(crate) fn record_event(
        &mut self,
        icon: &str,
        message: String,
        place: Option<usize>,
        receipt: Option<[usize; 2]>,
    ) {
        self.log_event(Event {
            at: self.now,
            icon: icon.into(),
            message,
            place,
            receipt,
            to: 0,
            only: 0,
        });
    }
    fn log_event(&mut self, e: Event) {
        self.log.insert(0, e);
        self.log.truncate(LOG);
    }
    /// A public event that also notifies the governments concerned.
    pub(crate) fn record_to(
        &mut self,
        icon: &str,
        message: String,
        place: Option<usize>,
        to: &[usize],
    ) {
        self.log_event(Event {
            at: self.now,
            icon: icon.into(),
            message,
            place,
            receipt: None,
            to: bits(to),
            only: 0,
        });
    }
    /// An event only the governments concerned see and are notified of.
    pub(crate) fn whisper(
        &mut self,
        icon: &str,
        message: String,
        place: Option<usize>,
        to: &[usize],
    ) {
        self.log_event(Event {
            at: self.now,
            icon: icon.into(),
            message,
            place,
            receipt: None,
            to: bits(to),
            only: bits(to),
        });
    }
    /// A private note for the commanding region about its own decision.
    pub(crate) fn note(&mut self, icon: &str, message: String, place: Option<usize>) {
        self.log_event(Event {
            at: self.now,
            icon: icon.into(),
            message,
            place,
            receipt: None,
            to: 0,
            only: bits(&[self.region]),
        });
    }
    pub(crate) fn pay(&mut self, (gold, power): (i64, i64)) -> Outcome {
        let r = &mut self.regions[self.region];
        check(r.gold >= gold, t!("game.not_enough_gold"))?;
        check(r.power >= power, t!("game.not_enough_influence"))?;
        r.gold -= gold;
        r.power -= power;
        Ok(())
    }
    pub fn apply(&mut self, w: &World, cmd: Command) -> Outcome {
        use Command::*;
        let valid = |id: usize| check(id < w.places.len(), t!("game.unknown_province"));
        let region = |id: usize| check(id < 20, t!("game.unknown_region"));
        let r = self.region;
        if self.victory.finished() && !matches!(cmd, FreePlay | Reset(_) | Join { .. } | Switch(_))
        {
            return Err(t!("game.campaign_over_host_can").into());
        }
        match cmd {
            ChangeCivic(i, k, end, rush) => self.change_civic(w, i, k, end, rush)?,
            Study(id) => self.study(id)?,
            UpgradeUnit(i, slot, expected) => {
                valid(i)?;
                let u = self.camps[i]
                    .building(slot)?
                    .kind
                    .unit()
                    .ok_or(t!("game.select_training_building"))?;
                check(self.levels[r][u] == expected, t!("game.unit_level_changed"))?;
                self.enqueue(w, i, Task::Research(slot))?
            }
            InvestTech(id, n, paid) => self.invest_tech(id, n, paid)?,
            Spy(i, op) => self.send_spy(w, i, op)?,
            TrainSpy => self.train_spy()?,
            PostSpy(i, focus) => self.post_spy(w, i, focus)?,
            Refocus(i, focus) => self.refocus(i, focus)?,
            RecallSpy(i) => self.recall_spy(i)?,
            Rush(i, key) => self.rush(w, i, key)?,
            Junction(order) => self.road_order(w, order)?,
            Harbor(action) => self.harbor_order(w, action)?,
            CoalitionOrder(action) => self.coalition_order(action)?,
            Trade(action) => self.trade_order(w, action)?,
            VictoryFocus(path) => {
                check(
                    self.can_choose_victory(),
                    t!("game.choose_victory_paths_before"),
                )?;
                self.victory.focus = path;
                let title = path.map_or(t!("game.all_paths"), |p| p.title());
                self.record(
                    "trophy",
                    format!("{} · {title}", t!("game.campaign_objective")),
                    None,
                );
            }
            FundScience => self.fund_science()?,
            FreePlay => {
                check(
                    self.victory.finished(),
                    t!("game.no_finished_campaign_continue"),
                )?;
                self.victory.free_play = true;
                self.record("flag", t!("game.free_play_started_campaign").into(), None);
            }
            ForeignPolicy(other, action) => self.foreign_policy(other, action)?,
            Declare(b) => self.declare(w, b)?,
            Neutrality(action) => self.neutrality(action)?,
            Propose(offer) => self.propose(w, offer)?,
            Answer(id, accept) => self.answer(w, id, accept)?,
            Retract(id) => self.retract(id)?,
            Message { to, text } => self.write_message(to, &text)?,
            ReadMessages(from) => self.read_messages(from),
            Reform(form, cards) => self.reform(form, cards)?,
            Talents(new) => self.learn_talents(new)?,
            Govern(form, cards, new) => self.govern(form, cards, new)?,
            ResetTalents => self.reset_talents()?,
            Capital(i) => self.move_capital(w, i)?,
            Join { region: n, name } => {
                self.seat(n, &name, false)?;
                self.region = n;
            }
            Passage(owner, areas) => self.request_passage(w, owner, areas)?,
            Exchange(deal, expected, weekly) => self.exchange(w, deal, expected, weekly)?,
            EndRoute(id) => self.end_route(id)?,
            LocalSupply(i, k) => self.local_supply(w, i, k)?,
            Produce(i, k) => self.produce(w, i, k)?,
            Workers {
                from,
                to,
                source,
                role,
                amount,
            } => self.reassign(w, from, to, source, role, amount)?,
            Deploy(i, post) => self.deploy(i, post)?,
            Civic(i, project) => self.project(w, i, project)?,
            Configure(rules) => {
                check_rules(&rules)?;
                self.rules = rules;
                self.record("settings", t!("game.campaign_rules_updated").into(), None);
            }
            Speed(v) => {
                check(v <= 10000, t!("game.choose_speed_up_10"))?;
                self.speed = v;
            }
            Advance(dt) => {
                check(
                    (1..=525600).contains(&dt),
                    t!("game.advance_between_one_minute"),
                )?;
                self.tick(w, dt);
            }
            AwaitShipment(id) => {
                let end = self
                    .trade
                    .shipments
                    .iter()
                    .find(|s| s.id == id && s.visible(self.region))
                    .ok_or(t!("game.shipment_already_delivered_or"))?
                    .end;
                self.tick(w, end - self.now);
                self.speed = 0;
            }
            Next => {
                let dt = self.next_event().ok_or(t!("game.no_pending_orders"))?;
                self.tick(w, dt);
            }
            Switch(n) => {
                region(n)?;
                check(
                    self.active_region(n) && !self.human(n),
                    t!("game.choose_free_region"),
                )?;
                self.region = n;
                self.record("flag", t!("game.assumed_command", REGIONS[n]), None)
            }
            Reset(n) => {
                region(n)?;
                let last = (self.climate, self.network.cipher);
                let setup = Setup {
                    peace: (self.peace.until - self.began).max(0) / 1440,
                    ..Default::default()
                };
                *self = Self::found(w, n, &setup);
                if last.0 != 0 {
                    self.settle_climate(last.0.into())
                }
                if last.1 != 0 {
                    self.settle_cipher(last.1)
                }
            }
            Assign(i, role, add) => self.assign(i, role, add)?,
            Rally(from, to) => self.set_rally(w, from, to)?,
            Queue(i, t) => self.enqueue(w, i, t)?,
            Cancel(i, index) => self.cancel(i, index)?,
            CancelJob(i, key) => self.cancel_job(i, key)?,
            ClearPlot(i, slot) => self.clear_plot(i, slot)?,
            March {
                from,
                to,
                kind,
                army,
                trespass,
            } => {
                check(kind.armed(), t!("game.choose_military_mission"))?;
                self.march(w, from, to, kind, army, trespass)?
            }
            Halt(id) => self.halt(w, id)?,
            Redirect {
                id,
                to,
                attack,
                trespass,
            } => self.redirect(w, id, to, attack, trespass)?,
            Gather(a) => self.gather(w, a)?,
            LiftSiege(i) => self.withdraw(w, i)?,
            Then(id, steps) => self.chain(w, id, steps)?,
            ThenSiege(i, steps) => self.chain_siege(w, i, steps)?,
            Recall { from, to, end } => self.recall(from, to, end)?,
            Invest(id) | Tax(id, _) => {
                check(self.owns(id), t!("game.select_province_you_control"))?;
                let name = w.places[id].city();
                let (icon, msg) = match cmd {
                    Invest(_) => {
                        let p = &self.provinces[id];
                        check(
                            p.jobs < 100 || p.wealth < 100 || p.happiness < 100,
                            t!("game.fully_developed"),
                        )?;
                        self.pay((self.invest_cost(r), 0))?;
                        let p = &mut self.provinces[id];
                        p.jobs = (p.jobs + 12).min(100);
                        p.wealth = (p.wealth + 8).min(100);
                        p.happiness = (p.happiness + 5).min(100);
                        ("bank", t!("game.new_jobs_funded", name))
                    }
                    Tax(_, v) => {
                        check(v <= 100, t!("game.tax_must_be_0"))?;
                        self.provinces[id].taxes = v;
                        ("coins", t!("game.taxes_set", v, name))
                    }
                    _ => unreachable!(),
                };
                self.note(icon, msg, Some(id));
            }
            TaxRegion(v) => {
                check(v <= 100, t!("game.tax_must_be_0"))?;
                for p in self.provinces.iter_mut().filter(|p| p.owner == r) {
                    p.taxes = v
                }
                self.note("coins", t!("game.taxes_set_every_province", v), None);
            }
            Care(i, care) => self.care(w, i, care)?,
            Border(action) => self.draw_border(w, action)?,
            Send {
                from,
                to,
                kind,
                men,
            } => {
                valid(from)?;
                check(
                    men <= self.provinces[from].troops,
                    t!("game.invalid_troop_count"),
                )?;
                self.march(w, from, to, kind, resize(self.camps[from].army, men), false)?;
            }
            Edit {
                target,
                owner,
                population,
                troops,
                jobs,
                happiness,
                taxes,
                wealth,
                support,
                whole,
            } => {
                valid(target)?;
                region(owner)?;
                check(
                    [jobs, happiness, taxes, wealth, Some(support)]
                        .into_iter()
                        .flatten()
                        .all(|v| v <= 100),
                    t!("game.percentages_campaign_points_must"),
                )?;
                check(
                    (1..=self.scale.population_limit()).contains(&population) && troops <= MAX_MEN,
                    t!("game.population_or_garrison_outside"),
                )?;
                check(
                    owner != self.provinces[target].owner
                        || troops + self.camps[target].reserved(self.scale) <= MAX_MEN,
                    t!("game.cancel_pending_training_before"),
                )?;
                self.change_owner(target, owner);
                self.set_army(target, resize(self.camps[target].army, troops));
                let area = w.places[target].region;
                for (i, p) in self.provinces.iter_mut().enumerate() {
                    if i == target || whole && w.places[i].region == area {
                        if i == target {
                            p.population = population;
                            p.influence[r] = support
                        }
                        p.jobs = jobs.unwrap_or(p.jobs);
                        p.happiness = happiness.unwrap_or(p.happiness);
                        p.taxes = taxes.unwrap_or(p.taxes);
                        p.wealth = wealth.unwrap_or(p.wealth);
                    }
                }
                let name = if whole {
                    REGIONS[area]
                } else {
                    w.places[target].city()
                };
                self.record("settings", t!("game.admin_updated", name), Some(target));
                self.check_unification();
            }
            Funds {
                region: n,
                gold,
                power,
            } => {
                region(n)?;
                check(
                    (0..=self.trade.gold_limit(n)).contains(&gold)
                        && (0..=MAX_FUNDS).contains(&power),
                    t!("game.limit_1_billion_including"),
                )?;
                self.regions[n] = Region { gold, power };
                self.record("coins", t!("game.reserves_updated", REGIONS[n]), None);
            }
            Steward(order) => self.steward(w, order)?,
        }
        Ok(())
    }
    /// Step across exact arrivals and midnights. Fast-forwarding produces identical outcomes.
    pub fn tick(&mut self, w: &World, minutes: i64) {
        let end = self.now + minutes;
        while self.now < end && !self.victory.finished() {
            let night = (self.now / 1440 + 1) * 1440;
            let before = self.now;
            let peace = self.peace.until;
            self.now = end
                .min(night)
                .min(self.next_event().map_or(end, |dt| before + dt))
                .min(if before < peace { peace } else { end });
            self.work(w, self.now - before);
            self.finish_field(w);
            self.finish_network(w);
            self.finish_harbors(w);
            if self.now == night {
                self.trade.yesterday = std::mem::take(&mut self.trade.today);
                self.trade.partners = [0; 20];
            }
            self.unload(w);
            if self.now == night {
                self.settle_treasury();
                self.review_bonds();
                self.review_passage(w);
                self.settle_trade(w);
                self.province_day();
                self.defections(w);
            }
            if self.now == peace {
                self.record("flag", t!("peace.over").into(), None)
            }
            let territory_event =
                !self.sieges.is_empty() || self.orders.first().is_some_and(|o| o.end <= self.now);
            while self.orders.first().is_some_and(|o| o.end <= self.now) {
                let o = self.orders.remove(0);
                self.arrive(w, o)
            }
            self.contest(w);
            self.siege_events(w);
            self.expire_proposals();
            // Resolve simultaneous arrivals and captures before awarding the campaign.
            if territory_event || self.now == night {
                self.check_unification();
            }
            if self.now == night && self.victory.result.is_none() {
                self.victory_midnight(w);
            }
        }
    }
    /// Gold to fund local jobs under the region's policies.
    pub fn invest_cost(&self, r: usize) -> i64 {
        (crate::catalog::item("jobs").gold - self.mods(r).invest).max(0)
    }
    fn arrive(&mut self, w: &World, mut o: Order) {
        if self.road_arrival(w, &mut o) {
            return;
        }
        let r = o.region;
        let owner = self.provinces[o.to].owner;
        let name = w.places[o.to].city();
        if o.kind == Mission::Attack && owner != r {
            if o.defender != Some(owner) {
                // A new owner protected by a truce or a treaty turns the column back.
                if let Err(why) = self.hostility_check(r, owner) {
                    self.retreat(r, o.from, o.army);
                    let msg = format!("{} · {why}", t!("game.attack_called_off", name));
                    return self.record_to("flag", msg, Some(o.to), &[r]);
                }
                self.aggression(w, r, Some(owner), &[], o.to);
            }
            return self.invade(w, o);
        }
        let mut taken = false;
        let msg = if owner == r {
            self.add_army(o.to, o.army);
            if o.kind.armed() {
                t!("game.arrived", number(o.men as i64), name)
            } else {
                t!("game.already_joined", name, REGIONS[r])
            }
        } else if o.kind == Mission::Transfer {
            self.retreat(r, o.from, o.army);
            t!("game.transfer_turned_back", name)
        } else {
            let gain = self.mission_gain(o.to, r, o.kind);
            self.mission_relations(r, owner, o.kind);
            let p = &mut self.provinces[o.to];
            p.influence[r] = (p.influence[r] + gain).min(100);
            let reputation = self.reputation(o.to, r);
            if reputation >= self.rules.threshold {
                taken = true;
                t!("game.joined_peacefully", name, REGIONS[r])
            } else {
                t!("game.reputation", name, reputation, REGIONS[r])
            }
        };
        if taken {
            self.welcome(o.to, r);
        }
        self.record_to(
            if taken { "flag" } else { o.kind.icon() },
            msg,
            Some(o.to),
            &[r, owner],
        );
        if o.kind.armed() && owner == r {
            self.go_on(w, r, w.depot(o.to), o.army, o.id, o.then)
        }
    }
}
