//! The teacher of the tutorials. The host says which goal the player is at. This finds the next
//! thing to press from what is on the screen, so a player who wanders off is led back, and
//! `web/coach.js` points at it and takes the color out of everything else.
use super::{
    barter::Partner,
    command::Source,
    economy::{BARTER, MARKET},
    warehouse::{BUY, SELL},
    *,
};
use crate::{
    treaty::{PLEDGES, Pledge},
    tutorial::{FAIR, FRIENDS, HOME, Lesson, SECOND, TARGET, barracks},
};
use serde::Deserialize;
use std::fmt::Write;

/// How much closer the camera stands than for the usual look at a province.
const CLOSER: f32 = 1.55;

/// What the host says about the lesson with every state of its scene.
#[derive(Deserialize)]
struct Report {
    lesson: String,
    goal: usize,
    /// The scene has just begun.
    fresh: bool,
    done: bool,
    /// The tokens that the player got for it now.
    gift: i64,
    next: Option<String>,
}
pub struct Coach {
    lesson: Lesson,
    goal: usize,
    /// The player has read what the lesson is about.
    begun: bool,
    done: bool,
    gift: i64,
    next: Option<Lesson>,
}
/// Something to press, by its CSS selector, and what to say about it.
struct Cue {
    at: String,
    text: String,
    /// Pressing it is only an offer. The rest keeps its color.
    offer: bool,
}
/// The first of them that is on the screen counts.
#[derive(Default)]
struct Cues(Vec<Cue>);
impl Cues {
    fn say(&mut self, at: &str, text: &str) {
        self.0.push(Cue {
            at: at.into(),
            text: text.into(),
            offer: false,
        })
    }
    fn press(&mut self, at: &str, label: &str) {
        self.say(at, &t!("tutorial.press", label))
    }
    fn offer(&mut self, at: &str, text: &str) {
        self.say(at, text);
        self.0.last_mut().unwrap().offer = true
    }
    /// A list of orders without the one that is wanted lies in the way.
    fn no_list(&mut self) {
        self.say("#orders [data-close-orders]", t!("tutorial.close_list"))
    }
}
/// The start of the action that gives an order to the host, as a selector.
fn act(start: &str) -> String {
    format!("[data-action^='act:{start}']:not([disabled])")
}

impl App {
    /// The news of the host about the lesson, before the state it belongs to.
    pub fn learn(&mut self, data: &str) {
        let Ok(r) = serde_json::from_str::<Report>(data) else {
            return;
        };
        let Some(lesson) = Lesson::find(&r.lesson) else {
            return;
        };
        if r.fresh {
            // Everything that the page remembers belongs to the scene before.
            self.initialized = false;
            self.layer = 3;
            self.lens = 0;
            self.yard = false;
            self.placing = None;
            self.dialog.clear()
        }
        let before = self.lesson.take().filter(|_| !r.fresh);
        let moved = before.as_ref().map(|c| c.goal) != Some(r.goal);
        self.lesson = Some(Coach {
            lesson,
            goal: r.goal,
            begun: r.goal > 0 || before.is_some_and(|c| c.begun),
            done: r.done,
            gift: r.gift,
            next: r.next.and_then(|code| Lesson::find(&code)),
        });
        if moved && !r.fresh {
            // The second building starts from the map.
            if lesson == Lesson::Build && r.goal == 2 {
                self.deselect();
                self.redraw()
            }
            self.find_lesson()
        }
    }
    /// The first card is read.
    pub fn begin_lesson(&mut self) {
        if let Some(c) = &mut self.lesson {
            c.begun = true
        }
        self.find_lesson()
    }
    /// Bring the place of the step into view, so close that its places stand apart.
    pub fn find_lesson(&mut self) {
        let Some(c) = &self.lesson else { return };
        self.focus(self.w.id(c.lesson.place(c.goal)));
        self.scale *= CLOSER;
        self.view();
        self.labels();
        self.movement()
    }
    /// Draw the card of the lesson. The browser shows the first cue that it finds.
    pub fn guide(&self) {
        let Some(c) = &self.lesson else { return };
        let steps = c.lesson.goals().len();
        let mut s = format!(
            "<header><small>{}</small><b>{}</b><a href='/game' class='quit' title='{}' aria-label='{}'>{}</a></header><div class='steps' role='img' aria-label='{}'>",
            t!("tutorial.tutorial"),
            c.lesson.title(),
            t!("tutorial.leave"),
            t!("tutorial.leave"),
            art::icon("close"),
            t!("tutorial.step", (c.goal + 1).min(steps), steps)
        );
        for k in 0..steps {
            let class = match k.cmp(&c.goal) {
                std::cmp::Ordering::Less => "done",
                std::cmp::Ordering::Equal if !c.done => "now",
                _ => "",
            };
            write!(s, "<i class='{class}'></i>").unwrap()
        }
        s += "</div>";
        if c.done {
            s += &c.farewell()
        } else if !c.begun {
            write!(
                s,
                "<p>{}</p><p class='gift'>{}{}</p><button class='primary' data-action='coach:begin'>{}</button>",
                c.lesson.about(),
                art::icon("coins"),
                t!("tutorial.promise", crate::catalog::PRICES.lesson),
                t!("tutorial.begin")
            )
            .unwrap()
        } else {
            let (title, why) = c.lesson.step(c.goal);
            write!(s, "<h2>{title}</h2><p class='why'>{why}</p>").unwrap();
            if c.lesson.pace(c.goal) > 0 {
                write!(
                    s,
                    "<p class='cue wait on'><i></i><span>{}</span></p>",
                    t!("tutorial.wait")
                )
                .unwrap()
            }
            for cue in self.cues(c.lesson, c.goal).0 {
                write!(
                    s,
                    "<p class='cue' data-at=\"{}\" {}>{}<span>{}</span></p>",
                    cue.at.replace('"', "&quot;"),
                    if cue.offer { "data-offer" } else { "" },
                    art::icon("right"),
                    cue.text
                )
                .unwrap()
            }
            // What stands in the way on a small screen.
            for (door, text) in [
                ("region-toggle", t!("tutorial.press", t!("play.details"))),
                ("tools-toggle", t!("tutorial.press", t!("word.more"))),
                ("panel-close", t!("tutorial.back_to_map").into()),
            ] {
                write!(
                    s,
                    "<p class='cue' data-door='{door}'>{}<span>{text}</span></p>",
                    art::icon("right")
                )
                .unwrap()
            }
            write!(
                s,
                "<footer><button data-action='coach:find' class='find'>{}{}</button><button data-lesson='{}'>{}</button></footer>",
                art::icon("focus"),
                t!("tutorial.find"),
                c.lesson.code(),
                t!("tutorial.again")
            )
            .unwrap()
        }
        attr(
            "coach",
            "data-card",
            match (c.done, c.begun) {
                (true, _) => "end",
                (_, false) => "start",
                _ => "step",
            },
        );
        html("coach", &s)
    }
    /// Whether another view or a screen lies over what the step needs. If so, say how to leave it.
    fn astray(&self, v: &mut Cues, layer: usize) -> bool {
        if !self.dialog.is_empty() {
            v.say(
                "#overlay [data-action='open:']",
                t!("tutorial.close_screen"),
            );
            return true;
        }
        if self.layer != layer {
            let lens = hud::lenses().into_iter().find(|l| l.0 == layer).unwrap();
            let at = format!("#lens [data-action='mode:{layer}']");
            v.say(&at, &t!("tutorial.open_view", lens.2));
            return true;
        }
        false
    }
    /// Lead to the panel of a province in a view where a click opens it.
    fn elsewhere(&self, v: &mut Cues, i: usize) -> bool {
        let there = self.show && self.selected == i && self.node.is_none();
        if !there {
            // In 3D the model of a city opens the card of the city first.
            if self.building == Some(works::Building::Town(i)) {
                let at = format!("#panel [data-action='pick:{i}']");
                v.press(&at, t!("works.open_town"))
            }
            let at = format!("#labels [data-action='pick:{i}']");
            v.say(&at, &t!("tutorial.click_city", self.w.places[i].city()))
        }
        !there
    }
    /// The next thing to press for a goal, from the last step back to the first.
    fn cues(&self, lesson: Lesson, goal: usize) -> Cues {
        let mut v = Cues::default();
        let [home, second, target] = [HOME, SECOND, TARGET].map(|code| self.w.id(code));
        match (lesson, goal) {
            (Lesson::Build, 0) => self.to_build(&mut v, "barracks"),
            (Lesson::Build, 1) => {
                v.offer("#panel [data-action^='rush:']", t!("tutorial.build_rush"))
            }
            (Lesson::Build, _) => self.to_build(&mut v, ""),
            (Lesson::Troops, 0) => self.to_train(&mut v, home),
            (Lesson::Troops, 2) => self.to_march(&mut v, home, second, false),
            (Lesson::Attack, 0) => self.to_march(&mut v, second, target, true),
            (Lesson::Economy, 0) => {
                if self.astray(&mut v, 1) || self.elsewhere(&mut v, home) {
                    return v;
                }
                v.say(
                    &format!("#panel {}", act(&format!("{{\"Produce\":[{home},0"))),
                    &t!("tutorial.choose", good(0)),
                );
                v.press(
                    "#panel [data-action='choose-product']",
                    t!("production.change"),
                );
                v.press(
                    &format!("#panel [data-action='economy_tab:{PRODUCTION}']"),
                    t!("economy.production"),
                )
            }
            (Lesson::Economy, 1) => {
                if self.astray(&mut v, 1) || self.elsewhere(&mut v, home) {
                    return v;
                }
                v.say(
                    "#panel [data-action='worker+:0']:not([disabled])",
                    t!("tutorial.add_worker"),
                );
                v.press(
                    &format!("#panel [data-action='economy_tab:{}']", LABOR),
                    t!("word.workers"),
                )
            }
            (Lesson::Trade, _) => self.to_trade(&mut v, goal),
            (Lesson::Happiness, 0) => {
                if self.astray(&mut v, 2) || self.elsewhere(&mut v, second) {
                    return v;
                }
                if self.tax_draft.is_some_and(|tax| tax <= FAIR) {
                    v.press("#panel .taxform .primary", t!("happiness.set_here"))
                } else {
                    v.say(
                        "#panel .taxform input[type=range]",
                        &t!("tutorial.lower_tax", FAIR),
                    )
                }
            }
            (Lesson::Happiness, 1) => {
                if self.placing.is_some() {
                    let at = format!(".junction[data-site=true][data-province='{second}']");
                    v.say(&at, t!("tutorial.hold_crossing"));
                    return v;
                }
                if self.astray(&mut v, 2) || self.elsewhere(&mut v, second) {
                    return v;
                }
                v.press("#panel [data-action='water']", t!("site.public_fountains"))
            }
            (Lesson::Government, 0) => {
                if self.dialog == "government" {
                    v.say(
                        "#overlay [data-action='reform']:not([disabled])",
                        t!("tutorial.reform"),
                    );
                    v.say(
                        "#overlay [data-action^='plan:']",
                        t!("tutorial.choose_plan"),
                    );
                } else {
                    v.press(
                        "#launch [data-action='open:government']",
                        t!("word.government"),
                    )
                }
            }
            (Lesson::Government, 1) => {
                if self.astray(&mut v, 0) || self.elsewhere(&mut v, target) {
                    return v;
                }
                v.press(
                    "#panel [data-action='order:talk']",
                    Mission::Diplomacy.title(),
                )
            }
            (Lesson::Diplomacy, 0) => {
                let b = FRIENDS[0];
                v.say(
                    "#overlay [data-action='propose']:not([disabled])",
                    t!("tutorial.propose"),
                );
                let pact = PLEDGES.iter().position(|p| *p == Pledge::Pact).unwrap();
                v.press(
                    &format!("#overlay [data-action='pledge:{pact}'][aria-pressed=false]"),
                    Pledge::Pact.title(),
                );
                v.press(
                    &format!("#overlay [data-action='deal:{b}']"),
                    t!("council.make_deal"),
                );
                v.say(
                    &format!("#overlay [data-action='peer:{b}']"),
                    &t!("tutorial.choose", REGIONS[b]),
                );
                v.press(
                    "#launch [data-action='open:diplomacy']",
                    t!("word.diplomacy"),
                )
            }
            (Lesson::Diplomacy, _) => {
                v.press(
                    "#overlay [data-action$=':1'][data-action^='answer:']",
                    t!("treaties.accept"),
                );
                v.press(
                    "#overlay [data-action='open:proposals']",
                    &t!("treaties.answer", self.asked()),
                );
                v.press("[data-action='open:proposals']", t!("hud.answer_proposal"));
                if self.dialog != "diplomacy" && !self.dialog.is_empty() {
                    self.astray(&mut v, self.layer);
                }
                v.press(
                    "#launch [data-action='open:diplomacy']",
                    t!("word.diplomacy"),
                )
            }
            _ => (),
        }
        v
    }
    /// A building through the button of the view, or through an intersection on the map.
    fn to_build(&self, v: &mut Cues, id: &str) {
        v.press(
            "#orders [data-action^='inspect-node:']",
            t!("barracks.build"),
        );
        v.no_list();
        if self.placing.is_some() {
            return v.say(".junction[data-site=true]", t!("tutorial.hold_crossing"));
        }
        if self.astray(v, 3) {
            return;
        }
        let list = if id.is_empty() {
            "#panel [data-action^='site:']:not([disabled]),#panel [data-action^='place:']:not([disabled])".into()
        } else {
            format!("#panel [data-action$=':{id}']:not([disabled])")
        };
        let text = match self.blueprint(id) {
            Some((_, name, _)) => t!("tutorial.build_this", name),
            None => t!("tutorial.build_any").into(),
        };
        v.say(&list, &text);
        if id.is_empty() {
            v.say(
                "#labels .junction[data-hold]",
                t!("tutorial.hold_any_crossing"),
            )
        } else {
            v.press("#lens [data-action='yard']", t!("barracks.build"))
        }
    }
    fn to_train(&self, v: &mut Cues, i: usize) {
        v.press(
            &format!("#orders [data-action='quick:train:{i}']"),
            t!("menu.train"),
        );
        v.no_list();
        if self.astray(v, TROOPS) {
            return;
        }
        if let Some(slot) = barracks(&self.w, &self.g) {
            v.say(
                &format!("#panel [data-action='train:{slot}']:not([disabled])"),
                t!("tutorial.train"),
            )
        }
        v.say(
            &format!("#labels [data-hold='orders:pick:{i}']"),
            &t!("tutorial.hold_city", self.w.places[i].city()),
        )
    }
    /// Select the troops of a province and send them to another one.
    fn to_march(&self, v: &mut Cues, from: usize, to: usize, attack: bool) {
        let depot = self.w.depot(to);
        let city = |i: usize| self.w.places[i].city();
        if attack {
            v.press(
                &format!("#orders [data-action='attack-now:{depot}']"),
                t!("menu.attack"),
            )
        } else {
            v.press(
                &format!("#orders [data-action='move-now:{depot}']"),
                t!("menu.move"),
            )
        }
        v.press(
            &format!("#orders [data-action='soldiers:{from}']"),
            t!("menu.select"),
        );
        v.no_list();
        if attack && self.target == Some((depot, true)) {
            v.say(
                "[data-action='trespass']:not([disabled]),[data-action='launch']:not([disabled])",
                t!("tutorial.confirm_attack"),
            )
        }
        if self.astray(v, TROOPS) {
            return;
        }
        if self.source() == Some(Source::Place(self.w.depot(from))) {
            v.say(
                &format!("#labels [data-drop='pick:{to}']"),
                &if attack {
                    t!("tutorial.hold_enemy", city(to))
                } else {
                    t!("tutorial.hold_goal", city(to))
                },
            )
        } else {
            v.say(
                &format!("#map [data-hold='soldiers:{from}']"),
                &t!("tutorial.hold_troops", city(from)),
            )
        }
    }
    fn to_trade(&self, v: &mut Cues, goal: usize) {
        if !self.dialog.is_empty() {
            self.astray(v, 1);
            return;
        }
        let (page, label) = match goal {
            1 => (BARTER, t!("economy.exchange")),
            _ => (MARKET, t!("economy.market")),
        };
        if self.layer != 1 || !self.show {
            return v.press("[data-action='marketplace']", t!("economy.market"));
        }
        if self.economy_tab != page {
            return v.press(
                &format!("#panel nav [data-action='economy_tab:{page}']"),
                label,
            );
        }
        let buying = self.trade_side == BUY;
        let side = |v: &mut Cues, side: usize, label: &str| {
            v.press(&format!("#panel [data-action='trade-side:{side}']"), label)
        };
        // Iron to buy, wood for the other province and stone for everybody.
        let good_at = [4, 1, 2][goal.min(2)];
        let ware = |v: &mut Cues| {
            v.say(
                &format!("#panel [data-action='goods:{good_at}']"),
                &t!("tutorial.choose", good(good_at)),
            )
        };
        match goal {
            0 if !buying => side(v, BUY, t!("warehouse.buy")),
            0 if self.market_good != good_at => ware(v),
            0 if self.till.is_some() => v.press("#panel form.till .primary:not([disabled])", "OK"),
            0 => v.say(
                "#panel [data-action^='till:buy:']:not([disabled])",
                t!("tutorial.buy_this"),
            ),
            1 if self.swap.with != Partner::Own => {
                v.press("#panel [data-action='partner:0']", t!("trade.my_provinces"))
            }
            1 if self.swap.load != good_at => v.say(
                &format!("#panel [data-action='move-good:{good_at}']"),
                &t!("tutorial.choose", good(good_at)),
            ),
            1 => v.press("#move-out .primary:not([disabled])", t!("word.send")),
            _ if buying => side(v, SELL, t!("warehouse.sell")),
            _ if self.market_good != good_at => ware(v),
            _ => {
                v.say(
                    "#panel form.post input[name=price]:invalid",
                    t!("tutorial.type_price"),
                );
                v.press(
                    "#panel form.post .primary:not([disabled])",
                    t!("trade.post_offer"),
                )
            }
        }
    }
}
impl Coach {
    /// What the player got and what comes next.
    fn farewell(&self) -> String {
        let mut s = format!("<h2>{}</h2>", t!("tutorial.finished"));
        if self.gift > 0 {
            write!(
                s,
                "<p class='gift won'>{}<strong>+{}</strong><span>{}</span></p>",
                art::icon("coins"),
                self.gift,
                t!("tutorial.gift")
            )
            .unwrap()
        }
        write!(s, "<p>{}</p>", self.lesson.moral()).unwrap();
        s += "<div class='duo'>";
        if let Some(next) = self.next {
            write!(
                s,
                "<button class='primary' data-lesson='{}'>{}</button>",
                next.code(),
                t!("tutorial.next", next.title())
            )
            .unwrap()
        }
        write!(s, "<a href='/game'>{}</a></div>", t!("tutorial.leave_done")).unwrap();
        s
    }
}
