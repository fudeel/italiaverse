pub mod areas;
pub mod camp;
pub mod diplomacy;
pub mod economy;
pub mod field;
pub mod game;
pub mod geo;
pub mod passage;
pub mod shipping;
pub mod siege;

#[cfg(target_arch = "wasm32")]
mod client;
