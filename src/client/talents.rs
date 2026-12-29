//! Two pages of the government screen. **Talents** has the branches with the points to spend:
//! a tap reads a talent and adds a point to a draft, and nothing counts until the draft is
//! learned. **Influence** says where the influence of a day comes from and what makes it grow.
use super::{art::icon, cabinet::tags, ui::button, *};
use crate::{
    catalog::known,
    language::decimal,
    politics::Modifiers,
    talents::{self, POLITICS, Talent, find, learn_check, rank},
};
use std::fmt::Write;

/// The pages of the government screen. The government itself comes first.
pub const TALENTS: usize = 1;
pub const INFLUENCE: usize = 2;

impl App {
    /// The buttons that change the page, with the points that wait to be spent.
    pub fn wings(&self) -> String {
        let mut s = String::from("<nav class='wings'>");
        for (k, title, badge) in [
            (0, t!("word.government"), 0),
            (TALENTS, t!("talents.talents"), self.points_left()),
            (INFLUENCE, t!("word.influence"), 0),
        ] {
            write!(
                s,
                "<button data-action='wing:{k}' aria-pressed='{}'>{title}{}</button>",
                self.wing == k,
                if badge > 0 {
                    format!("<b class='badge'>{badge}</b>")
                } else {
                    String::new()
                }
            )
            .unwrap()
        }
        s + "</nav>"
    }
    /// The talents of the government with the draft on top.
    fn drafted(&self) -> Vec<String> {
        let mut learned = self.g.government(self.g.region).talents.clone();
        learned.extend(self.learn.iter().cloned());
        learned
    }
    fn points_left(&self) -> usize {
        let free = self.g.free_points(self.g.region);
        free.saturating_sub(self.learn.len())
    }
    pub fn talents_view(&self) -> String {
        let g = &self.g;
        let r = g.region;
        let learned = self.drafted();
        let left = self.points_left();
        let have = t!("talents.of_all", g.talent_points(r), POLITICS.points);
        let mut s = format!(
            "<section class='points'><b>{left}</b><div><b>{}</b><small>{have} · {}</small></div>{}</section>",
            t!("talents.to_spend", left),
            match g.next_point(r) {
                Some(wait) => t!("talents.next_in", duration(wait)),
                None => t!("talents.all_points").into(),
            },
            if g.government(r).talents.is_empty() || self.unlearn {
                String::new()
            } else {
                button("unlearn", "close", t!("talents.reset"), "secondary")
            }
        );
        if self.unlearn {
            write!(
                s,
                "<section class='unlearn'><p>{}</p><div class='duo'><button type='button' class='secondary' data-action='unlearn'>{}</button><button type='button' class='danger' data-action='unlearn:1'>{}</button></div></section>",
                t!("talents.reset_ask", g.talent_points(r)),
                t!("word.cancel"),
                t!("talents.reset_yes")
            )
            .unwrap()
        }
        s += "<div class='branches'>";
        for (k, b) in POLITICS.branches.iter().enumerate() {
            write!(
                s,
                "<section class='branch b{}'><h3>{}<span>{}</span><em>{}</em></h3><div class='tree'>",
                k % 4,
                icon(&b.icon),
                known(&b.name),
                talents::spent(&learned, b, usize::MAX)
            )
            .unwrap();
            for t in &b.talents {
                if let Some((_, need)) = t.requires.as_deref().and_then(find) {
                    write!(
                        s,
                        "<i class='root{}' style='grid-area:{}/{}/{}/{}'></i>",
                        if rank(&learned, &need.id) >= need.ranks {
                            " lit"
                        } else {
                            ""
                        },
                        need.row,
                        t.column,
                        t.row + 1,
                        t.column + 1
                    )
                    .unwrap()
                }
            }
            for t in &b.talents {
                s += &self.talent_node(t, &learned, left)
            }
            s += "</div></section>"
        }
        s + "</div>" + &self.talent_bar(&learned, left)
    }
    fn talent_node(&self, t: &Talent, learned: &[String], left: usize) -> String {
        let n = rank(learned, &t.id);
        let state = if n == t.ranks {
            "full"
        } else if left > 0 && learn_check(learned, &t.id).is_ok() {
            "open"
        } else if n > 0 {
            "some"
        } else {
            "locked"
        };
        let name = t!("talents.rank", known(&t.name), n, t.ranks);
        format!(
            "<button class='talent {state}{}' data-action='talent:{}' aria-pressed='{}' title='{name}' aria-label='{name}' style='grid-area:{}/{}'>{}<b>{n}/{}</b></button>",
            if self.learn.contains(&t.id) {
                " draft"
            } else {
                ""
            },
            t.id,
            self.talent == t.id,
            t.row,
            t.column,
            icon(&t.icon),
            t.ranks
        )
    }
    /// The talent that was tapped, with what it gives now and next, and the button that learns
    /// the draft.
    fn talent_bar(&self, learned: &[String], left: usize) -> String {
        let mut s = String::from("<footer id='reform' class='talent-bar'>");
        if let Some((_, t)) = find(&self.talent) {
            let n = rank(learned, &t.id);
            write!(
                s,
                "<div class='talent-card'>{}<div><b>{}</b>",
                icon(&t.icon),
                t!("talents.rank", known(&t.name), n, t.ranks)
            )
            .unwrap();
            for (label, ranks, shown) in [
                (t!("talents.now"), n, n > 0),
                (t!("talents.next"), n + 1, n < t.ranks),
            ] {
                if shown {
                    let mut gives = Modifiers::default();
                    for _ in 0..ranks {
                        gives.add(&t.gives)
                    }
                    write!(
                        s,
                        "<div class='effects'><small>{label}</small>{}</div>",
                        tags(&Modifiers::default(), &gives)
                    )
                    .unwrap()
                }
            }
            if n < t.ranks {
                let why = learn_check(learned, &t.id).err();
                let why = why.or((left == 0).then(|| t!("talents.no_points").into()));
                if let Some(why) = why {
                    write!(s, "<p class='missing'>{why}</p>").unwrap()
                }
            }
            s += "</div></div>"
        } else {
            write!(s, "<p>{}</p>", t!("talents.hint")).unwrap()
        }
        if !self.learn.is_empty() {
            write!(
                s,
                "<div class='duo'><button type='button' class='secondary' data-action='forget'>{}</button><button type='button' class='primary' data-action='learn'>{}</button></div>",
                t!("word.undo"),
                t!("talents.apply", self.learn.len())
            )
            .unwrap()
        }
        s + "</footer>"
    }
    /// Change the page, read a talent and add a point to the draft, or send it.
    pub fn use_talents(&mut self, cmd: &str, data: &str) {
        match cmd {
            "wing" => {
                self.wing = data.parse().unwrap_or(0);
                self.unlearn = false
            }
            "talent" => {
                let free = self.points_left() > 0;
                if free && learn_check(&self.drafted(), data).is_ok() {
                    self.learn.push(data.into())
                }
                self.unlearn = false;
                self.talent = data.into()
            }
            "learn" if !self.learn.is_empty() => {
                self.negotiating = true;
                return send(Command::Talents(self.learn.clone()));
            }
            "unlearn" if data == "1" => {
                self.negotiating = true;
                self.learn.clear();
                return send(Command::ResetTalents);
            }
            "unlearn" => self.unlearn = !self.unlearn,
            _ => self.learn.clear(),
        }
        self.dialog_view()
    }
    /// Every source of influence with its share of the day and a way to make it grow.
    pub fn influence_view(&self) -> String {
        let g = &self.g;
        let r = g.region;
        let day = g.influence(r);
        let (mut people, mut happy, mut jobs, mut wealth) = (0, 0, 0, 0);
        for p in g.provinces.iter().filter(|p| p.owner == r) {
            let n = u64::from(p.population);
            people += n;
            happy += n * u64::from(p.happiness);
            jobs += n * u64::from(p.jobs);
            wealth += n * u64::from(p.wealth)
        }
        let share = |v: u64| v / people.max(1);
        let limit = POLITICS.influence.limit_pct;
        let home = g.home(&self.w);
        let mut s = format!(
            "<section class='points'><b>{:+}</b><div><b>{}</b><small>{}</small></div></section><p>{}</p><div class='sources'>",
            day.total,
            t!("cabinet.influence_day"),
            t!("influence.you_have", number(g.regions[r].power)),
            t!("influence.how")
        );
        let rows = [
            (
                "wing:0".into(),
                "crown",
                t!("influence.base"),
                t!("influence.base_line").into(),
                day.base,
            ),
            (
                "open:wellbeing".into(),
                "happy",
                t!("influence.happy_people"),
                t!("influence.happy_line", share(happy)),
                day.happiness,
            ),
            (
                format!("services:{home}"),
                "jobs",
                t!("word.economy"),
                t!("influence.economy_line", share(jobs), share(wealth)),
                day.economy,
            ),
            (
                "mode:0".into(),
                "heart",
                t!("trust.people"),
                t!("influence.trust_line").into(),
                day.trust,
            ),
            (
                "mode:0".into(),
                "horn",
                t!("mission.propaganda"),
                t!(
                    "influence.propaganda_line",
                    day.points,
                    day.propaganda_pct,
                    limit
                ),
                day.propaganda,
            ),
            (
                "open:diplomacy".into(),
                "deal",
                t!("influence.presence"),
                t!(
                    "influence.presence_line",
                    g.government(r).cards.len(),
                    day.ties,
                    day.presence_pct,
                    limit
                ),
                day.presence,
            ),
            (
                "wing:0".into(),
                "scroll",
                t!("influence.policies"),
                t!("influence.policies_line").into(),
                day.policies,
            ),
            (
                format!("wing:{TALENTS}"),
                "star",
                t!("talents.talents"),
                t!("influence.talents_line").into(),
                day.talents,
            ),
            (
                "open:opening".into(),
                "alert",
                t!("influence.penalty"),
                t!("influence.penalty_line").into(),
                day.penalty,
            ),
        ];
        for (action, symbol, title, line, value) in rows {
            if value == 0 && symbol == "alert" {
                continue;
            }
            write!(
                s,
                "<button class='source{}' data-action='{action}'>{}<span><b>{title}</b><small>{line}</small></span><strong>{}{}</strong></button>",
                if value == 0 { " none" } else { "" },
                icon(symbol),
                if value < 0 { "−" } else { "+" },
                decimal(value.abs() as f64 / 100., 1)
            )
            .unwrap()
        }
        s + "</div>"
    }
}
