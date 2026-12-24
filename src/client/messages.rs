//! The message screen: the other players on one side, one conversation on the other. A message
//! leaves only after a long press on its button or on Enter, which `web/hold.js` measures.
use super::{
    art::{crest, icon},
    ui::button,
    *,
};
use crate::messages::MAX_LENGTH;
use std::fmt::Write;

/// Milliseconds the button is held before the message leaves.
const HOLD: u32 = 5000;

pub const TITLE: &str = "Messages";

/// Every other word of this screen, in one place.
mod text {
    use super::HOLD;
    pub const WRITE: &str = "Message";
    pub const ALONE: &str =
        "No other player is in this game yet. Computer governments do not read messages.";
    pub const FRESH: &str = "New";
    pub const YOUR_TURN: &str = "Your turn to answer";
    pub const WAITING: &str = "Waiting for their answer";
    pub const START: &str = "No messages yet";
    pub const PLACEHOLDER: &str = "Write your message";
    pub const HOLDING: &str = "Keep holding";
    pub const PLAYERS: &str = "Players";
    pub fn first(name: &str) -> String {
        format!("Write the first message to {name}. Only the two of you can read it.")
    }
    pub fn hold(gold: i64) -> String {
        format!("Hold {} seconds to send · {gold} gold", HOLD / 1000)
    }
    pub fn early() -> String {
        format!(
            "Not sent. Hold the button or Enter for {} seconds.",
            HOLD / 1000
        )
    }
    pub fn rule(gold: i64) -> String {
        format!("Each message costs {gold} gold. Then you wait for the answer.")
    }
}
/// Words that another player typed, safe inside the page.
fn safe(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out += "&amp;",
            '<' => out += "&lt;",
            '>' => out += "&gt;",
            '"' => out += "&quot;",
            '\'' => out += "&#39;",
            c => out.push(c),
        }
    }
    out
}

impl App {
    /// The other players, whoever wrote last first.
    fn correspondents(&self) -> Vec<usize> {
        let g = &self.g;
        let mut list: Vec<usize> = (0..REGIONS.len())
            .filter(|&b| b != g.region && g.human(b))
            .collect();
        list.sort_by_key(|&b| {
            let last = g.messages.iter().rposition(|m| m.involves(b));
            std::cmp::Reverse(last)
        });
        list
    }
    /// The conversation on the screen: the one chosen, or the one that matters most.
    fn correspondent(&self) -> Option<usize> {
        let list = self.correspondents();
        let unread = |&&b: &&usize| self.g.unread(self.g.region, Some(b)) > 0;
        self.letter
            .filter(|b| list.contains(b))
            .or_else(|| list.iter().find(unread).copied())
            .or_else(|| list.first().copied())
    }
    pub fn open_messages(&mut self, b: Option<usize>) {
        self.letter = b;
        self.letter = self.correspondent();
        self.notes.retain(|e| e.icon != "mail");
        self.open("messages");
        self.read_messages()
    }
    /// Tell the host that the conversation on the screen has been read.
    fn read_messages(&self) {
        let g = &self.g;
        if let Some(b) = self.correspondent()
            && g.unread(g.region, Some(b)) > 0
            && !g.victory.finished()
            && g.active_region(g.region)
        {
            send(Command::ReadMessages(b))
        }
    }
    pub fn messages_view(&self) -> String {
        if self.correspondents().is_empty() {
            return format!("<p class='tip'>{}</p>", text::ALONE);
        }
        format!(
            "<div class='mail'><nav id='mail-players' data-scroll aria-label='{}'>{}</nav><section><div id='mail-thread' role='log'>{}</div><div id='mail-writer'>{}</div></section></div>",
            text::PLAYERS,
            self.mail_players(),
            self.mail_thread(),
            self.mail_writer()
        )
    }
    /// An update from the host changes only the parts that differ, so the words being typed and
    /// the keyboard of a phone stay in place.
    pub fn refresh_messages(&mut self) {
        self.notes.retain(|e| e.icon != "mail");
        if self.correspondents().is_empty() {
            return self.dialog_view();
        }
        html("mail-players", &self.mail_players());
        html("mail-thread", &self.mail_thread());
        html("mail-writer", &self.mail_writer());
        self.read_messages()
    }
    fn mail_players(&self) -> String {
        let g = &self.g;
        let r = g.region;
        let open = self.correspondent();
        let mut s = String::new();
        for b in self.correspondents() {
            let unread = g.unread(r, Some(b)) > 0;
            let state = if unread {
                text::FRESH
            } else if g.awaits_reply(r, b) {
                text::WAITING
            } else if g.awaits_reply(b, r) {
                text::YOUR_TURN
            } else {
                text::START
            };
            let p = g.player(b).unwrap();
            write!(
                s,
                "<button class='{}' data-action='message:{b}' aria-pressed='{}'>{}<span><b><i class='seat{}'></i>{}</b><small>{}</small><small class='state'>{state}</small></span></button>",
                if unread { "fresh" } else { "" },
                open == Some(b),
                crest(b),
                if p.online { " on" } else { "" },
                p.name,
                REGIONS[b],
            )
            .unwrap()
        }
        s
    }
    fn mail_thread(&self) -> String {
        let g = &self.g;
        let Some(b) = self.correspondent() else {
            return String::new();
        };
        let mut s = String::from("<div>");
        for m in g.conversation(g.region, b) {
            write!(
                s,
                "<p class='{}'><span dir='auto'>{}</span><small>{} · {}</small></p>",
                if m.from == g.region { "mine" } else { "theirs" },
                safe(&m.text),
                date(m.at),
                time(m.at)
            )
            .unwrap()
        }
        if g.conversation(g.region, b).next().is_none() {
            let name = g.player(b).map_or(REGIONS[b], |p| &p.name);
            write!(s, "<p class='tip'>{}</p>", text::first(name)).unwrap()
        }
        s + "</div>"
    }
    /// The words and the button, or the reason to wait.
    fn mail_writer(&self) -> String {
        let g = &self.g;
        let Some(b) = self.correspondent() else {
            return String::new();
        };
        let price = g.message_cost();
        let check = g.message_check(b);
        let poor = g.regions[g.region].gold < price;
        if let Err(why) = &check
            && (!poor || g.awaits_reply(g.region, b))
        {
            return format!("<p class='wait'>{}<span>{why}</span></p>", icon("clock"));
        }
        format!(
            "<form class='operations' id='message-{b}'><input type='hidden' name='form' value='message'><input type='hidden' name='to' value='{b}'><textarea name='text' rows='2' maxlength='{MAX_LENGTH}' required placeholder='{0}' aria-label='{0}'></textarea><button type='button' class='hold' data-hold='{HOLD}' data-early='{1}' {2}><i></i><span class='idle'>{3}</span><span class='busy'>{4}</span></button></form><small class='{5}'>{6}</small>",
            text::PLACEHOLDER,
            text::early(),
            if check.is_err() { "disabled" } else { "" },
            text::hold(price),
            text::HOLDING,
            if check.is_err() { "missing" } else { "" },
            check.err().unwrap_or_else(|| text::rule(price))
        )
    }
    /// The way to the conversation from the card of a government that a player runs.
    pub fn message_link(&self, b: usize) -> String {
        if !self.g.human(b) {
            return String::new();
        }
        button(&format!("message:{b}"), "mail", text::WRITE, "secondary")
    }
}
