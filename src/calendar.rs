//! The calendar. A campaign counts its own minutes in `Game::now`, and all rules use those.
//! `Game::epoch` turns them into the date and the time on the clocks of Italy, which the screens
//! show and the seasons and the weather follow. Dates are minutes since the start of 2026.
use crate::game::Game;

const DAY: i64 = 1440;
/// Days between 1970 and the start of 2026.
const START_OF_2026: i64 = new_year(2026);

/// Days between 1970 and the first of January.
const fn new_year(year: i64) -> i64 {
    365 * (year - 1970) + (year - 1969) / 4 - (year - 1901) / 100 + (year - 1601) / 400
}
/// Whether the clocks of Italy show summer time at a minute since 1970: from the last Sunday of
/// March to the last Sunday of October, both at one o'clock in the morning in London.
fn summer(minute: i64) -> bool {
    let day = minute.div_euclid(DAY);
    let mut year = 1970 + day / 366;
    while new_year(year + 1) <= day {
        year += 1
    }
    let leap = new_year(year + 1) - new_year(year) - 365;
    // Both months have 31 days, and 1 January 1970 was a Thursday.
    let [from, to] = [89, 303].map(|k| {
        let last = new_year(year) + leap + k;
        (last - (last + 4) % 7) * DAY + 60
    });
    (from..to).contains(&minute)
}
/// The date on the clocks of Italy at a moment in milliseconds since 1970.
pub fn italian(ms: i64) -> i64 {
    let minute = ms.div_euclid(60_000);
    minute - START_OF_2026 * DAY + if summer(minute) { 120 } else { 60 }
}
/// The moment in milliseconds since 1970 of a time such as 2026-12-26T15:00:00Z.
pub fn moment(text: &str) -> Option<i64> {
    let (day, time) = text.strip_suffix('Z')?.split_once('T')?;
    let numbers =
        |s: &str, by: char| -> Option<Vec<i64>> { s.split(by).map(|n| n.parse().ok()).collect() };
    let (day, time) = (numbers(day, '-')?, numbers(time, ':')?);
    let (&[year, month @ 1..=12, day], &[hour, minute, second]) = (&day[..], &time[..]) else {
        return None;
    };
    let leap = new_year(year + 1) - new_year(year) - 365;
    let months = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let past = months[month as usize - 1] + if month > 2 { leap } else { 0 };
    let days = new_year(year) + past + day - 1;
    Some((((days * 24 + hour) * 60 + minute) * 60 + second) * 1000)
}

impl Game {
    /// The date of a minute of this campaign.
    pub fn date(&self, at: i64) -> i64 {
        self.epoch + at
    }
    /// Let a new campaign begin at a date. Its days end at midnight in Italy.
    pub fn begin(&mut self, date: i64) {
        self.now = date.rem_euclid(DAY);
        if self.peace.until > 0 {
            self.peace.until += self.now - self.began
        }
        self.epoch = date - self.now;
        self.began = self.now;
        for c in &mut self.camps {
            c.product_from = self.now
        }
        for e in &mut self.log {
            e.at = self.now
        }
    }
    /// Continue at another date, for a campaign in real time that stood still for a while. What
    /// already happened keeps its date.
    pub fn resume(&mut self, date: i64) {
        let pause = date - self.date(self.now);
        self.epoch += pause;
        if pause > 0 {
            let past = self.log.iter_mut().map(|e| &mut e.at);
            for at in past.chain(self.messages.iter_mut().map(|m| &mut m.at)) {
                *at -= pause
            }
        }
    }
}

#[test]
fn italian_clocks() {
    let at = |text: &str| italian(moment(text).unwrap());
    let date = |month_start: i64, day: i64, hour: i64, minute: i64| {
        ((month_start + day - 1) * 24 + hour) * 60 + minute
    };
    assert_eq!(at("2025-12-31T23:00:00Z"), 0);
    assert_eq!(at("2026-12-26T15:18:54Z"), date(334, 26, 16, 18));
    // In 2026 summer time runs from 29 March to 25 October.
    assert_eq!(at("2026-03-29T00:59:00Z"), date(59, 29, 1, 59));
    assert_eq!(at("2026-03-29T01:00:00Z"), date(59, 29, 3, 0));
    assert_eq!(at("2026-08-15T10:00:00Z"), date(212, 15, 12, 0));
    assert_eq!(at("2026-10-25T00:59:00Z"), date(273, 25, 2, 59));
    assert_eq!(at("2026-10-25T01:00:00Z"), date(273, 25, 2, 0));
    // In the leap year 2028 it runs from 26 March to 29 October.
    let hours = |a: &str, b: &str| (at(b) - at(a)) / 60;
    assert_eq!(hours("2028-02-28T12:00:00Z", "2028-03-01T12:00:00Z"), 48);
    assert_eq!(hours("2028-03-26T00:00:00Z", "2028-03-26T01:00:00Z"), 2);
    assert_eq!(hours("2028-10-29T00:00:00Z", "2028-10-29T01:00:00Z"), 0);
    for wrong in [
        "",
        "2026-12-26",
        "2026-13-01T00:00:00Z",
        "2026-12-26T15:00Z",
    ] {
        assert_eq!(moment(wrong), None, "{wrong}");
    }
}
