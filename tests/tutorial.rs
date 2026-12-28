//! Every tutorial can be completed with the orders it explains, step by step and in time.
use versalis::{
    camp::{Kind, Task, count},
    economy::Deal,
    game::{Command, Game, Mission},
    geo::World,
    logistics::{Action as Trade, Audience, Payment},
    network::RoadOrder,
    passage::Travel,
    politics::Card,
    treaty::{Offer, Pledge},
    tutorial::{FAIR, FRIENDS, HOME, LESSONS, Lesson, REGION, SECOND, TARGET},
};

struct Class {
    w: World,
    g: Game,
    lesson: Lesson,
    met: usize,
}
impl Class {
    fn begin(lesson: Lesson) -> Self {
        let w = World::new(include_str!("../data/italy.topo.json"));
        let g = lesson.scene(&w, "Anita").unwrap();
        assert_eq!(lesson.reached(&w, &g, 0), 0, "{lesson:?} begins at once");
        Self {
            w,
            g,
            lesson,
            met: 0,
        }
    }
    fn id(&self, code: &str) -> usize {
        self.w.id(code)
    }
    /// Give an order and expect to be that many goals further.
    fn order(&mut self, cmd: Command, goals: usize) {
        self.g.apply(&self.w, cmd).unwrap();
        self.look(goals)
    }
    fn look(&mut self, goals: usize) {
        let met = self.lesson.reached(&self.w, &self.g, self.met);
        assert_eq!(met - self.met, goals, "{:?} at {}", self.lesson, self.met);
        self.met = met
    }
    /// Wait for the present goal at its pace. Nobody waits longer than half a minute.
    fn wait(&mut self) {
        let pace = self.lesson.pace(self.met);
        assert!(pace > 0, "{:?} at {} stands still", self.lesson, self.met);
        let before = self.met;
        for _ in 0..30 {
            self.g.tick(&self.w, pace);
            self.met = self.lesson.reached(&self.w, &self.g, self.met);
            if self.met > before {
                return;
            }
        }
        panic!("{:?} at {} takes too long", self.lesson, self.met)
    }
    fn end(self) {
        assert_eq!(self.met, self.lesson.goals().len(), "{:?}", self.lesson)
    }
    fn crossing(&self, i: usize, n: usize) -> usize {
        let areas = self.w.places[i].areas.iter().copied();
        areas.filter(|&a| self.w.junction(a)).nth(n).unwrap()
    }
    fn march(&self, to: usize, attack: bool) -> Command {
        let from = if attack { SECOND } else { HOME };
        let from = self.id(from);
        Command::Junction(RoadOrder::March {
            from: self.w.depot(from),
            to: self.w.depot(to),
            army: self.g.camps[from].army,
            attack,
            trespass: attack,
        })
    }
}

#[test]
fn every_lesson_has_a_code_of_its_own_and_texts() {
    for l in LESSONS {
        assert_eq!(Lesson::find(l.code()), Some(l));
        assert!(!l.goals().is_empty() && !l.title().is_empty() && !l.line().is_empty());
        // The first step waits for the player, not for the clock.
        assert_eq!(l.pace(0), 0);
        assert_eq!(l.pace(l.goals().len()), 0);
    }
    assert_eq!(Lesson::find("none"), None);
}
#[test]
fn a_scene_is_the_same_every_time_and_survives_saving() {
    let w = World::new(include_str!("../data/italy.topo.json"));
    for l in LESSONS {
        let g = l.scene(&w, "Anita").unwrap();
        assert_eq!(g, l.scene(&w, "Anita").unwrap());
        let copy: Game = serde_json::from_slice(&serde_json::to_vec(&g).unwrap()).unwrap();
        assert_eq!(g, copy);
        assert_eq!(g.region, REGION);
        assert!(g.owns(w.id(HOME)) && g.owns(w.id(SECOND)) && !g.owns(w.id(TARGET)));
    }
}
#[test]
fn building() {
    let mut c = Class::begin(Lesson::Build);
    let i = c.id(HOME);
    let place = |area| {
        Command::Junction(RoadOrder::Place {
            area,
            plot: 0,
            kind: Kind::Barracks,
        })
    };
    c.order(place(c.crossing(i, 0)), 1);
    c.wait();
    let trap = RoadOrder::Build(c.crossing(i, 1), "barricade".into());
    c.order(Command::Junction(trap), 1);
    c.end()
}
#[test]
fn construction_tokens_end_the_wait_at_once() {
    let mut c = Class::begin(Lesson::Build);
    let i = c.id(HOME);
    let order = RoadOrder::Place {
        area: c.crossing(i, 0),
        plot: 0,
        kind: Kind::Barracks,
    };
    c.order(Command::Junction(order), 1);
    let key = c.g.camps[i].queue[0].id;
    c.order(Command::Rush(i, key), 1)
}
#[test]
fn troops() {
    let mut c = Class::begin(Lesson::Troops);
    let i = c.id(HOME);
    let slot = c.g.camps[i].slot(Kind::Barracks).unwrap();
    c.order(Command::Queue(i, Task::Train(slot)), 1);
    c.wait();
    c.order(c.march(c.id(SECOND), false), 1);
    c.wait();
    c.end()
}
#[test]
fn attack() {
    let mut c = Class::begin(Lesson::Attack);
    let i = c.id(TARGET);
    let travel = Travel::Troops {
        region: REGION,
        target: Some(i),
    };
    let (trip, closed) = c.g.march_route(&c.w, c.id(SECOND), i, travel);
    assert!(closed.is_empty());
    assert_eq!(c.w.invasion(*trip.stops.last().unwrap()).len(), 1);
    c.order(c.march(i, true), 1);
    c.wait();
    c.wait();
    assert!(count(c.g.camps[i].army) > 20);
    c.end()
}
#[test]
fn economy() {
    let mut c = Class::begin(Lesson::Economy);
    let i = c.id(HOME);
    assert!(c.g.forecast_stock(&c.w, i, 0) < 0);
    assert_eq!(c.g.camps[i].idle(), 2);
    c.order(Command::Produce(i, 0), 1);
    c.order(Command::Assign(i, 0, true), 0);
    c.order(Command::Assign(i, 0, true), 1);
    c.wait();
    assert!(c.g.forecast_stock(&c.w, i, 0) > 0);
    c.end()
}
#[test]
fn trade() {
    let mut c = Class::begin(Lesson::Trade);
    let i = c.id(HOME);
    let mut iron = c.g.network.commerce.listings.iter().filter(|l| l.good == 4);
    let listing = iron.next().expect("Somebody sells iron").id;
    let take = Trade::Take {
        listing,
        province: i,
    };
    c.order(Command::Trade(take), 1);
    // Some town nearby buys wood.
    let deal = |other: usize| Deal {
        region: REGION,
        home: i,
        other,
        partner: c.g.provinces[other].owner,
        good: 1,
        amount: 100,
        import: false,
    };
    let towns = (0..c.w.places.len()).filter(|&j| !c.g.owns(j)).map(deal);
    let mut quotes = towns.filter_map(|d| Some((d, c.g.quote(&c.w, d).ok()?.net(d))));
    let (deal, net) = quotes.find(|q| q.1 > 0).expect("A town that buys wood");
    c.order(Command::Exchange(deal, net, false), 1);
    let post = Trade::Post {
        province: i,
        wanted: false,
        good: 2,
        qty: 50,
        price: Payment {
            good: None,
            amount: 300,
        },
        audience: Audience::Market,
    };
    c.order(Command::Trade(post), 1);
    c.end()
}
#[test]
fn happiness() {
    let mut c = Class::begin(Lesson::Happiness);
    let i = c.id(SECOND);
    let before = c.g.target(i);
    c.order(Command::Tax(i, FAIR), 1);
    let fountains = RoadOrder::Civic {
        area: c.crossing(i, 0),
        kind: versalis::field::Project::Water,
    };
    c.order(Command::Junction(fountains), 1);
    c.wait();
    assert!(c.g.target(i) > before + 30);
    c.end()
}
#[test]
fn government() {
    let mut c = Class::begin(Lesson::Government);
    let form = c.g.government(REGION).form;
    c.order(Command::Reform(form, vec![Card::TaxReform]), 1);
    let talk = Command::Send {
        from: c.id(SECOND),
        to: c.id(TARGET),
        kind: Mission::Diplomacy,
        men: 0,
    };
    c.order(talk, 1);
    c.wait();
    c.end()
}
#[test]
fn diplomacy() {
    let mut c = Class::begin(Lesson::Diplomacy);
    let pact = Offer {
        to: FRIENDS[0],
        pledges: vec![Pledge::Pact],
        ..Default::default()
    };
    assert!(c.g.acceptance(&c.w, REGION, &pact) >= 0);
    c.order(Command::Propose(pact), 1);
    let id = c.g.diplomacy.pending(FRIENDS[1], REGION).unwrap().id;
    c.order(Command::Answer(id, true), 1);
    assert!(!c.g.diplomacy.bonds.is_empty());
    c.end()
}
#[test]
fn what_was_reached_stays_reached() {
    let mut c = Class::begin(Lesson::Build);
    let i = c.id(HOME);
    let order = RoadOrder::Place {
        area: c.crossing(i, 0),
        plot: 0,
        kind: Kind::Barracks,
    };
    c.order(Command::Junction(order), 1);
    let key = c.g.camps[i].queue[0].id;
    c.order(Command::CancelJob(i, key), 0);
    assert_eq!(c.met, 1)
}
