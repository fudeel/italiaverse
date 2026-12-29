// First, because the other modules use its macro.
#[macro_use]
pub mod language;

pub mod areas;
pub mod books;
pub mod borders;
pub mod calendar;
pub mod camp;
pub mod capital;
pub mod catalog;
pub mod chain;
pub mod chart;
pub mod coalitions;
pub mod comuni;
pub mod diplomacy;
pub mod economy;
pub mod espionage;
pub mod field;
pub mod frontier;
pub mod game;
pub mod geo;
pub mod guests;
pub mod harbor;
pub mod influence;
pub mod lobby;
pub mod logistics;
pub mod messages;
pub mod network;
pub mod neutrality;
pub mod orders;
pub mod passage;
pub mod peace;
pub mod politics;
pub mod production;
pub mod reputation;
pub mod sea;
pub mod setup;
pub mod shipping;
pub mod siege;
pub mod sight;
pub mod steward;
pub mod talents;
pub mod treasury;
pub mod treaty;
pub mod trust;
pub mod tutorial;
pub mod victory;
pub mod warehouse;
pub mod weather;

#[cfg(target_arch = "wasm32")]
mod client;
