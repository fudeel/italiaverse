//! Political talents. Every government gets one point at each midnight of the campaign, up to ten,
//! and spends them in branches. A talent has ranks, its row opens with the points spent above it
//! in the same branch, and some talents need another one first. What is learned stays until the
//! player takes everything back. Then the points are gone as well and come back one a day.
//!
//! The branches are in `data/politics.json`. Their effects are the same `Modifiers` that the
//! form of government and its cards change, so every formula and every forecast has them.
use crate::{
    catalog::known,
    game::Game,
    politics::{Card, Form, Modifiers, Slot},
};
use serde::Deserialize;
use std::sync::LazyLock;

const DAY: i64 = 1440;
pub const COLUMNS: usize = 3;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Talent {
    pub id: String,
    pub name: String,
    /// Its sign, one of the icons of the client.
    pub icon: String,
    /// Both count from 1.
    pub row: usize,
    pub column: usize,
    pub ranks: usize,
    /// A talent of the same column that needs all of its ranks first.
    #[serde(default)]
    pub requires: Option<String>,
    /// What each rank gives.
    pub gives: Modifiers,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Branch {
    pub name: String,
    pub icon: String,
    /// The kind of policies that the branch holds above its talents. Kinds without a branch go
    /// to the first one.
    #[serde(default)]
    pub slot: Option<Slot>,
    pub talents: Vec<Talent>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Politics {
    pub influence: crate::influence::Sources,
    /// The most points a government can have.
    pub points: usize,
    /// Points in the rows above, in the same branch, that open the next row.
    pub points_per_row: usize,
    pub branches: Vec<Branch>,
}
pub static POLITICS: LazyLock<Politics> = LazyLock::new(|| {
    let p: Politics =
        serde_json::from_str(crate::catalog::politics_source()).expect("Invalid politics.json");
    let plain = |s: &str| !s.is_empty() && !s.contains(['<', '>', '&', '"', '\'']);
    let code = |s: &str| {
        !s.is_empty()
            && s.bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
    };
    assert!(p.influence.valid(), "Invalid sources of influence");
    assert!(
        (1..=100).contains(&p.points) && p.points_per_row <= 20 && !p.branches.is_empty(),
        "Invalid number of talent points"
    );
    let mut ids = std::collections::BTreeSet::new();
    for b in &p.branches {
        assert!(plain(&b.name) && code(&b.icon), "Invalid branch {}", b.name);
        for t in &b.talents {
            let same = |x: &&Talent| x.column == t.column;
            assert!(
                code(&t.id)
                    && ids.insert(&t.id)
                    && plain(&t.name)
                    && code(&t.icon)
                    && (1..=10).contains(&t.row)
                    && (1..=COLUMNS).contains(&t.column)
                    && (1..=10).contains(&t.ranks)
                    && t.gives.sensible()
                    && b.talents
                        .iter()
                        .filter(same)
                        .filter(|x| x.row == t.row)
                        .count()
                        == 1,
                "Invalid talent {}",
                t.id
            );
            assert!(
                t.requires.as_ref().is_none_or(|id| {
                    let mut column = b.talents.iter().filter(same);
                    column.any(|x| x.id == *id && x.row < t.row)
                }),
                "{} needs a talent above it",
                t.id
            );
        }
    }
    p
});
/// A talent by its id, and the number of its branch.
pub fn find(id: &str) -> Option<(usize, &'static Talent)> {
    POLITICS.branches.iter().enumerate().find_map(|(k, b)| {
        let t = b.talents.iter().find(|t| t.id == id)?;
        Some((k, t))
    })
}
/// The rank of a talent among the points spent.
pub fn rank(learned: &[String], id: &str) -> usize {
    learned.iter().filter(|x| *x == id).count()
}
/// Points spent in a branch, only in the rows above `row`.
pub fn spent(learned: &[String], branch: &Branch, row: usize) -> usize {
    let above = branch.talents.iter().filter(|t| t.row < row);
    above.map(|t| rank(learned, &t.id)).sum()
}
/// Whether one more rank of a talent fits on top of the points spent.
pub fn learn_check(learned: &[String], id: &str) -> Result<(), String> {
    let (k, t) = find(id).ok_or(t!("talents.unknown"))?;
    let branch = &POLITICS.branches[k];
    if rank(learned, id) >= t.ranks {
        return Err(t!("talents.complete").into());
    }
    let open = (t.row - 1) * POLITICS.points_per_row;
    if spent(learned, branch, t.row) < open {
        return Err(t!("talents.needs_points", open, known(&branch.name)));
    }
    if let Some(need) = &t.requires {
        let (_, need) = find(need).expect("Checked in POLITICS");
        if rank(learned, &need.id) < need.ranks {
            return Err(t!("talents.needs_talent", known(&need.name), need.ranks));
        }
    }
    Ok(())
}
/// What the points spent add up to.
pub fn gifts(learned: &[String]) -> Modifiers {
    let mut m = Modifiers::default();
    for (_, t) in learned.iter().filter_map(|id| find(id)) {
        m.add(&t.gives)
    }
    m
}

impl Game {
    /// The minute from which the points of a government count: the beginning of the campaign, or
    /// the last time it took its talents back.
    fn talents_from(&self, r: usize) -> i64 {
        self.governments[r].reset.max(self.began)
    }
    /// All points a government has now, spent or not: one for every midnight.
    pub fn talent_points(&self, r: usize) -> usize {
        let days = self.now.div_euclid(DAY) - self.talents_from(r).div_euclid(DAY);
        (days.max(0) as usize).min(POLITICS.points)
    }
    /// Points a government can spend.
    pub fn free_points(&self, r: usize) -> usize {
        let spent = self.governments[r].talents.len();
        self.talent_points(r).saturating_sub(spent)
    }
    /// Minutes until the next point, unless it has all of them.
    pub fn next_point(&self, r: usize) -> Option<i64> {
        (self.talent_points(r) < POLITICS.points).then(|| DAY - self.now.rem_euclid(DAY))
    }
    /// Whether the commanding region can learn these talents, in this order.
    pub fn talents_check(&self, new: &[String]) -> Result<(), String> {
        let r = self.region;
        if new.is_empty() {
            return Err(t!("politics.nothing_changed").into());
        }
        if new.len() > self.free_points(r) {
            return Err(t!("talents.no_points").into());
        }
        let mut learned = self.governments[r].talents.clone();
        for id in new {
            learn_check(&learned, id)?;
            learned.push(id.clone())
        }
        Ok(())
    }
    pub(crate) fn learn_talents(&mut self, new: Vec<String>) -> Result<(), String> {
        self.talents_check(&new)?;
        let learned = &mut self.governments[self.region].talents;
        learned.extend(new.iter().cloned());
        let mut names: Vec<String> = vec![];
        for (n, id) in new.iter().enumerate() {
            if !new[..n].contains(id)
                && let Some((_, t)) = find(id)
            {
                names.push(t!(
                    "talents.rank",
                    known(&t.name),
                    rank(learned, id),
                    t.ranks
                ))
            }
        }
        let msg = t!("talents.learned", names.join(", "));
        self.note("star", msg, None);
        Ok(())
    }
    /// Change the government and learn talents in one go, or do neither.
    pub(crate) fn govern(
        &mut self,
        form: Form,
        cards: Vec<Card>,
        new: Vec<String>,
    ) -> Result<(), String> {
        self.talents_check(&new)?;
        self.reform(form, cards)?;
        self.learn_talents(new)
    }
    /// Take every talent back. The points are gone too and come back one a day.
    pub(crate) fn reset_talents(&mut self) -> Result<(), String> {
        let now = self.now;
        let g = &mut self.governments[self.region];
        if g.talents.is_empty() {
            return Err(t!("talents.nothing_to_reset").into());
        }
        g.talents.clear();
        g.reset = now;
        self.note("star", t!("talents.taken_back").into(), None);
        Ok(())
    }
    /// A server can change the branches. What does not fit any more gives its points back.
    pub(crate) fn settle_talents(&mut self) {
        for r in 0..self.governments.len() {
            let points = self.talent_points(r);
            let mut kept: Vec<String> = vec![];
            for id in std::mem::take(&mut self.governments[r].talents) {
                if kept.len() < points && learn_check(&kept, &id).is_ok() {
                    kept.push(id)
                }
            }
            self.governments[r].talents = kept
        }
    }
}
