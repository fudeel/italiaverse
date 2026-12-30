//! Who may cross a province. Treaties open the whole land of a government to another one. On top
//! of that a government opens or closes each province by itself, to all others or only to some.
//! Its own choice comes before every treaty and lasts until it changes it or loses the province.
//! It counts for troops and cargo. Enemies at war fight their way in, and neutral countries treat
//! everybody alike.
use crate::{
    game::Game,
    geo::{REGIONS, World},
};
use serde::{Deserialize, Serialize};

/// What a computer government thinks less of whoever closes a border that a treaty had opened.
pub const INSULT: i16 = -10;
/// All governments, one bit each.
const ALL: u32 = (1 << REGIONS.len()) - 1;

/// The choices of a government for one province, one bit for each other government. Whoever is in
/// neither list passes as the treaties say.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Border {
    open: u32,
    shut: u32,
}
impl Border {
    pub fn choice(self, r: usize) -> Option<bool> {
        match (self.open >> r & 1, self.shut >> r & 1) {
            (1, _) => Some(true),
            (_, 1) => Some(false),
            _ => None,
        }
    }
    fn choose(&mut self, r: usize, choice: Option<bool>) {
        self.open &= !(1 << r);
        self.shut &= !(1 << r);
        match choice {
            Some(true) => self.open |= 1 << r,
            Some(false) => self.shut |= 1 << r,
            None => (),
        }
    }
    pub(crate) fn valid(self, owner: usize) -> bool {
        self.open & self.shut == 0 && (self.open | self.shut) & !(ALL & !(1 << owner)) == 0
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub enum Action {
    /// Open a province to these governments, close it to them, or leave them to the treaties.
    Set(usize, Vec<usize>, Option<bool>),
    /// Give every province of the region the border of this one.
    Copy(usize),
}

impl Game {
    /// What the holder of a province chose for a government. None leaves it to the treaties.
    pub fn border(&self, i: usize, guest: usize) -> Option<bool> {
        let p = &self.provinces[i];
        if self.neutral(p.owner).is_some() {
            return None;
        }
        p.border.choice(guest)
    }
    /// Whether a treaty or a coalition opens all land of a government to another one.
    pub fn treaty_opens(&self, owner: usize, guest: usize) -> bool {
        self.partners(guest, owner) || self.diplomacy.open_borders(owner, guest)
    }
    /// Whether a government may cross a province in peace, without asking for it.
    pub fn admits(&self, i: usize, guest: usize) -> bool {
        let owner = self.provinces[i].owner;
        if owner == guest {
            return true;
        }
        match self.neutral(owner) {
            Some(n) => n.open,
            None if self.diplomacy.at_war(owner, guest) => false,
            None => self
                .border(i, guest)
                .unwrap_or_else(|| self.treaty_opens(owner, guest)),
        }
    }
    pub fn border_check(&self, action: &Action) -> Result<(), String> {
        let r = self.region;
        let (&i, regions) = match action {
            Action::Set(i, regions, _) => (i, &regions[..]),
            Action::Copy(i) => (i, &[][..]),
        };
        if !self.owns(i) {
            return Err(t!("game.select_province_you_control").into());
        }
        if self.neutral(r).is_some() {
            return Err(t!("neutrality.roads_same_for_all", REGIONS[r]));
        }
        let set = matches!(action, Action::Set(..));
        if set && regions.is_empty() || regions.iter().any(|&b| b >= REGIONS.len() || b == r) {
            return Err(t!("diplomacy.choose_another_active_government").into());
        }
        Ok(())
    }
    pub(crate) fn draw_border(&mut self, w: &World, action: Action) -> Result<(), String> {
        self.border_check(&action)?;
        let r = self.region;
        let (i, places, border) = match action {
            Action::Set(i, regions, choice) => {
                let mut border = self.provinces[i].border;
                for b in regions {
                    border.choose(b, choice)
                }
                (i, vec![i], border)
            }
            Action::Copy(i) => {
                let own = (0..self.provinces.len()).filter(|&j| self.owns(j));
                (i, own.collect(), self.provinces[i].border)
            }
        };
        let others: Vec<usize> = (0..REGIONS.len())
            .filter(|&b| b != r && self.active_region(b))
            .collect();
        // Whoever has passage through some local areas of a province may cross it too.
        let passes = |g: &Self, j: usize, b: usize| {
            let d = &g.diplomacy;
            let mut held = d.passage.iter().filter(|p| p.guest == b);
            g.admits(j, b) || held.any(|p| w.areas[p.area].province == j && g.passage_valid(w, p))
        };
        let before: Vec<Vec<bool>> = others
            .iter()
            .map(|&b| places.iter().map(|&j| passes(self, j, b)).collect())
            .collect();
        for &j in &places {
            self.provinces[j].border = border
        }
        for (&b, old) in others.iter().zip(before) {
            let changed = |now: bool| {
                let mut turned = places.iter().zip(&old);
                turned.any(|(&j, &old)| old != now && passes(self, j, b) == now)
            };
            let (opened, closed) = (changed(true), changed(false));
            // A gift that is taken back is no breach of a treaty.
            let promised = self.treaty_opens(r, b)
                || self
                    .diplomacy
                    .passage
                    .iter()
                    .any(|p| (p.owner, p.guest) == (r, b) && p.until > self.now);
            if closed && promised {
                self.adjust_opinion(b, r, INSULT)
            }
            let what = if places.len() == 1 {
                w.places[i].city().to_owned()
            } else {
                t!("count.provinces", places.len())
            };
            let msg = match (opened, closed) {
                (true, _) => t!("borders.opened_to", REGIONS[r], REGIONS[b], what),
                (_, true) => t!("borders.closed_to", REGIONS[r], REGIONS[b], what),
                _ => continue,
            };
            // Another player hears of it once a day, however often it goes back and forth.
            let told = |e: &crate::game::Event| e.message == msg && e.at > self.now - 1440;
            if self.human(b) && !self.log.iter().any(told) {
                self.whisper("branch", msg, Some(i), &[b])
            }
        }
        self.review_ties();
        self.note("branch", t!("borders.changed", w.places[i].city()), Some(i));
        Ok(())
    }
    /// A government that grants passage opens the border it had closed there to the same guest.
    pub(crate) fn unlock(&mut self, w: &World, areas: &[usize], guest: usize) {
        for &a in areas {
            let border = &mut self.provinces[w.areas[a].province].border;
            if border.choice(guest) == Some(false) {
                border.choose(guest, None)
            }
        }
    }
}
