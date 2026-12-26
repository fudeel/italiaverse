//! Private messages between players, paid with gold. A conversation goes back and forth: after
//! writing to a player the sender waits for the answer, so nobody can flood anyone else. Only
//! the two players receive the words. The history just tells the receiver that a message came.
use crate::{game::Game, geo::REGIONS, network::Result};
use serde::{Deserialize, Serialize};

pub const MAX_LENGTH: usize = 280;
/// Messages kept of each conversation, the newest ones.
pub const KEPT: usize = 30;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Message {
    pub from: usize,
    pub to: usize,
    pub at: i64,
    pub text: String,
    /// The receiver has not opened the conversation since.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub unread: bool,
}
impl Message {
    pub fn between(&self, a: usize, b: usize) -> bool {
        (self.from, self.to) == (a, b) || (self.from, self.to) == (b, a)
    }
    pub fn involves(&self, r: usize) -> bool {
        self.from == r || self.to == r
    }
}
/// What a player typed as one line of plain text, which can be empty. The client escapes it
/// before it goes into a page.
pub(crate) fn tidy(s: &str, max: usize) -> Result<String> {
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.chars().any(char::is_control) {
        return Err(t!("messages.plain_text_only").into());
    }
    if s.chars().count() > max {
        return Err(t!("messages.use_up_characters", max));
    }
    Ok(s)
}

impl Game {
    /// Gold for one message.
    pub fn message_cost(&self) -> i64 {
        crate::catalog::item("message").gold
    }
    /// The messages between two players, oldest first.
    pub fn conversation(&self, a: usize, b: usize) -> impl DoubleEndedIterator<Item = &Message> {
        self.messages.iter().filter(move |m| m.between(a, b))
    }
    /// `from` wrote last and waits for the answer of `to`.
    pub fn awaits_reply(&self, from: usize, to: usize) -> bool {
        self.conversation(from, to)
            .next_back()
            .is_some_and(|m| m.from == from)
    }
    /// Messages from `b`, or from everyone, that `r` has not opened.
    pub fn unread(&self, r: usize, b: Option<usize>) -> usize {
        self.messages
            .iter()
            .filter(|m| m.to == r && m.unread && b.is_none_or(|b| m.from == b))
            .count()
    }
    /// Whether the commanding player may write to `to` now. The screen shows the reason.
    pub fn message_check(&self, to: usize) -> Result {
        let r = self.region;
        let why = if self.victory.finished() {
            t!("messages.campaign_over")
        } else if to >= REGIONS.len() || to == r || !self.human(r) {
            t!("messages.choose_another_player")
        } else if !self.human(to) {
            t!("messages.computer_runs_region_does")
        } else if !self.active_region(r) {
            t!("messages.you_hold_no_province")
        } else if !self.active_region(to) {
            t!("messages.player_holds_no_province")
        } else if self.awaits_reply(r, to) {
            let name = self.player(to).map_or(REGIONS[to], |s| &s.name);
            return Err(t!("messages.wait_until_answers_last", name));
        } else if self.regions[r].gold < self.message_cost() {
            t!("game.not_enough_gold")
        } else {
            return Ok(());
        };
        Err(why.into())
    }
    pub(crate) fn write_message(&mut self, to: usize, words: &str) -> Result {
        self.message_check(to)?;
        let text = tidy(words, MAX_LENGTH)?;
        if text.is_empty() {
            return Err(t!("messages.write_message_first").into());
        }
        let from = self.region;
        self.pay((self.message_cost(), 0))?;
        self.messages.push(Message {
            from,
            to,
            at: self.now,
            text,
            unread: true,
        });
        let mut extra = self.conversation(from, to).count().saturating_sub(KEPT);
        self.messages.retain(|m| {
            let drop = extra > 0 && m.between(from, to);
            extra -= usize::from(drop);
            !drop
        });
        self.whisper(
            "mail",
            t!("messages.new_message_from", REGIONS[from]),
            None,
            &[to],
        );
        Ok(())
    }
    /// The commanding player has the conversation with `from` on the screen.
    pub(crate) fn read_messages(&mut self, from: usize) {
        let r = self.region;
        for m in &mut self.messages {
            m.unread &= m.to != r || m.from != from;
        }
    }
    /// The next player of a region starts without the letters of the last one.
    pub fn forget_messages(&mut self, r: usize) {
        self.messages.retain(|m| !m.involves(r));
        self.forget_notes(r);
    }
    pub(crate) fn check_messages(&self) -> Result {
        if self.messages.iter().any(|m| {
            m.from.max(m.to) >= REGIONS.len()
                || m.from == m.to
                || m.text.chars().count() > MAX_LENGTH
        }) {
            return Err("Invalid messages".into());
        }
        Ok(())
    }
}
