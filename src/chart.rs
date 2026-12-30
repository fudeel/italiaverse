//! The ground of the 2D map: outlines of the shallows and the high land, and the places of the
//! signs for mountains, woods, fields and waves. `src/bin/terrain.rs -- --chart` writes the file
//! and `src/client/ground.rs` draws it. No rule reads it.
use serde::Deserialize;

pub const PEAK: i32 = 0;
pub const MOUNT: i32 = 1;
pub const HILL: i32 = 2;
pub const PINES: i32 = 3;
pub const WOOD: i32 = 4;
pub const GROVE: i32 = 5;
pub const FIELD: i32 = 6;
pub const VINES: i32 = 7;
pub const FARM: i32 = 8;
pub const TREES: i32 = 9;
pub const WAVES: i32 = 10;
pub const VOLCANO: i32 = 11;

/// The kind, the place, the width and the look of a sign, from 0 to 99. It stands on its place.
/// All lengths in the file are tenths of a map unit.
pub type Sign = [i32; 5];

#[derive(Deserialize)]
pub struct Chart {
    /// Everything within a distance of the land, the widest first.
    pub shallows: Vec<Vec<Vec<i32>>>,
    /// Everything above a height, the lowest first.
    pub heights: Vec<Vec<Vec<i32>>>,
    /// What stands on the map from afar, nearby and, on top of that, close up.
    pub far: Vec<Sign>,
    pub near: Vec<Sign>,
    pub close: Vec<Sign>,
}
pub fn chart() -> Chart {
    serde_json::from_str(include_str!("../data/chart.json")).unwrap()
}
