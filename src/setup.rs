//! What an administrator decides before a campaign begins: what every region starts with, the
//! rules, and how the campaign can be won. The defaults are the campaign that players start.
use crate::{
    camp::{Army, MAX_STOCK, MAX_WORKERS},
    catalog::{Development, Stock},
    game::{Game, MAX_FUNDS, Rules, START_ARMY, START_WORKERS, check_rules},
    geo::{REGIONS, World},
    peace::{MAX_PEACE, PEACE_DAYS},
    steward::MAX_GOODS,
    victory::Path,
};
use serde::{Deserialize, Serialize};

/// The most troops of one kind that a region starts with.
pub const MAX_TROOPS: u32 = 500;
/// Food, wood and stone lie in the towns. The camp counts them in fifths.
pub const STORES: [i64; 3] = [360, 380, 320];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Setup {
    pub gold: i64,
    pub power: i64,
    pub tokens: i64,
    /// Food, wood and stone in every town, then the other goods of the region.
    pub goods: Stock,
    /// Infantry, armor and artillery of a region. Specialists need their research.
    pub army: [u32; 3],
    pub workers: u32,
    pub rules: Rules,
    /// One way to win besides unification, or all of them.
    pub focus: Option<Path>,
    /// Days until the best score wins.
    pub season: i64,
    /// Days of peace at the start. Zero is a campaign without them.
    pub peace: i64,
}
impl Default for Setup {
    fn default() -> Self {
        let region = Development::default();
        let mut goods = region.reserve;
        goods[..3].copy_from_slice(&STORES);
        Self {
            gold: 2450,
            power: 120,
            tokens: region.tokens,
            goods,
            army: [START_ARMY[0], START_ARMY[1], START_ARMY[2]],
            workers: START_WORKERS,
            rules: Rules::default(),
            focus: None,
            season: 365,
            peace: PEACE_DAYS,
        }
    }
}
impl Setup {
    pub fn troops(&self) -> Army {
        let [infantry, armor, artillery] = self.army;
        [infantry, armor, artillery, 0, 0]
    }
    pub fn check(&self) -> Result<(), String> {
        let within = |ok: bool, msg: &str| if ok { Ok(()) } else { Err(msg.to_owned()) };
        within(
            (0..=MAX_FUNDS).contains(&self.gold) && (0..=MAX_FUNDS).contains(&self.power),
            t!("setup.gold_influence_go_up"),
        )?;
        within(
            self.goods[..3].iter().all(|v| (0..=MAX_STOCK).contains(v)),
            t!("steward.town_stores_up_9"),
        )?;
        within(
            self.goods[3..]
                .iter()
                .chain([&self.tokens])
                .all(|v| (0..=MAX_GOODS).contains(v)),
            t!("steward.goods_tokens_go_up"),
        )?;
        within(
            self.army.iter().all(|&n| n <= MAX_TROOPS),
            t!("setup.region_starts_up_500"),
        )?;
        // Valle d'Aosta has one province, and every region starts with the same.
        within(
            (1..=MAX_WORKERS).contains(&self.workers),
            t!("setup.region_starts_1_24"),
        )?;
        within(
            (7..=3650).contains(&self.season),
            t!("setup.season_lasts_7_3"),
        )?;
        within(
            (0..=MAX_PEACE).contains(&self.peace),
            t!("setup.peace_lasts_0_365"),
        )?;
        check_rules(&self.rules)
    }
}
impl Game {
    /// A campaign with the start and the rules of an administrator.
    pub fn with(w: &World, r: usize, setup: &Setup) -> Result<Self, String> {
        setup.check()?;
        if r >= REGIONS.len() {
            return Err(t!("game.unknown_region").into());
        }
        Ok(Self::found(w, r, setup))
    }
}
