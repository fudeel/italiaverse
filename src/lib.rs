pub mod areas;
pub mod camp;
pub mod diplomacy;
pub mod economy;
pub mod field;
pub mod game;
pub mod geo;
pub mod lobby;
pub mod passage;
pub mod politics;
pub mod shipping;
pub mod siege;
pub mod sight;
pub mod treasury;
pub mod treaty;
pub mod works;

#[cfg(target_arch = "wasm32")]
mod client;
