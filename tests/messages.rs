//! Messages between players: the price, one message until the answer, and who can read them.
use versalis::{
    catalog::item,
    game::{Command::*, Game, SAVE_VERSION},
    geo::World,
    messages::{KEPT, MAX_LENGTH},
};
const LAZIO: usize = 11;
const UMBRIA: usize = 9;
const TOSCANA: usize = 8;
const ABRUZZO: usize = 12;

/// Three players and seventeen computer governments.
fn campaign() -> (World, Game) {
    let w = World::new(include_str!("../data/italy.topo.json"));
    let mut g = Game::new(&w, LAZIO);
    for (r, name) in [(LAZIO, "Giulia"), (UMBRIA, "Marco"), (TOSCANA, "Dana")] {
        g.seat(r, name, r == LAZIO).unwrap();
    }
    (w, g)
}
fn write(w: &World, g: &mut Game, from: usize, to: usize, text: &str) -> Result<(), String> {
    g.region = from;
    let text = text.into();
    g.apply(w, Message { to, text })
}

#[test]
fn a_message_costs_gold_and_the_next_one_waits_for_the_answer() {
    let (w, mut g) = campaign();
    let price = item("message").gold;
    assert!(price > 0);
    let gold = |g: &Game, r: usize| g.regions[r].gold;
    let start = gold(&g, LAZIO);
    write(&w, &mut g, LAZIO, UMBRIA, "  Peace on\n our border? ").unwrap();
    assert_eq!(gold(&g, LAZIO), start - price);
    assert_eq!(gold(&g, UMBRIA), start);
    assert_eq!(g.messages[0].text, "Peace on our border?");
    // The second message is refused and costs nothing.
    let before = g.clone();
    let err = write(&w, &mut g, LAZIO, UMBRIA, "Hello?").unwrap_err();
    assert!(err.contains("Marco"), "{err}");
    assert_eq!(g, before);
    // Every conversation has its own turn.
    write(&w, &mut g, LAZIO, TOSCANA, "Shall we trade?").unwrap();
    assert_eq!(gold(&g, LAZIO), start - 2 * price);
    // The answer costs the same and hands the turn back.
    write(&w, &mut g, UMBRIA, LAZIO, "Yes").unwrap();
    assert_eq!(gold(&g, UMBRIA), start - price);
    assert!(write(&w, &mut g, UMBRIA, LAZIO, "And?").is_err());
    write(&w, &mut g, LAZIO, UMBRIA, "Good").unwrap();
    assert!(write(&w, &mut g, LAZIO, TOSCANA, "Well?").is_err());
    // Time alone does not open the turn again.
    g.tick(&w, 5 * 1440);
    assert!(write(&w, &mut g, LAZIO, UMBRIA, "Hello?").is_err());
}

#[test]
fn a_message_needs_words_gold_and_a_player_who_can_answer() {
    let (w, mut g) = campaign();
    let before = g.clone();
    for (to, text) in [
        (UMBRIA, " \n ".to_owned()),
        (UMBRIA, "a\u{7}b".into()),
        (UMBRIA, "é".repeat(MAX_LENGTH + 1)),
        (LAZIO, "Me".into()),
        (ABRUZZO, "A computer".into()),
        (20, "Nobody".into()),
    ] {
        assert!(write(&w, &mut g, LAZIO, to, &text).is_err(), "{to} {text}");
        assert_eq!(g, before);
    }
    g.regions[LAZIO].gold = item("message").gold - 1;
    let err = write(&w, &mut g, LAZIO, UMBRIA, "Broke").unwrap_err();
    assert!(err.contains("gold"), "{err}");
    g.regions[LAZIO].gold += 1;
    write(&w, &mut g, LAZIO, UMBRIA, &"é".repeat(MAX_LENGTH)).unwrap();
    assert_eq!(g.regions[LAZIO].gold, 0);
    for p in g.provinces.iter_mut().filter(|p| p.owner == TOSCANA) {
        p.owner = LAZIO
    }
    assert!(write(&w, &mut g, UMBRIA, TOSCANA, "Still there?").is_err());
    assert!(write(&w, &mut g, TOSCANA, UMBRIA, "Help").is_err());
}

#[test]
fn only_the_two_players_can_read_a_conversation() {
    let (w, mut g) = campaign();
    let secret = "Attack Firenze at dawn";
    write(&w, &mut g, LAZIO, UMBRIA, secret).unwrap();
    for r in 0..20 {
        let sent = serde_json::to_string(&g.look(&w, r)).unwrap();
        assert_eq!(sent.contains(secret), [LAZIO, UMBRIA].contains(&r), "{r}");
        // Only the receiver hears that a message came.
        let news = g.view(r).log.iter().any(|e| e.icon == "mail");
        assert_eq!(news, r == UMBRIA, "{r}");
    }
    assert!(g.log.iter().all(|e| !e.message.contains(secret)));
    // Opening the conversation counts it as read, for its receiver alone.
    assert_eq!(g.unread(UMBRIA, None), 1);
    g.region = LAZIO;
    g.apply(&w, ReadMessages(UMBRIA)).unwrap();
    g.region = TOSCANA;
    g.apply(&w, ReadMessages(LAZIO)).unwrap();
    assert_eq!(g.unread(UMBRIA, Some(LAZIO)), 1);
    g.region = UMBRIA;
    g.apply(&w, ReadMessages(LAZIO)).unwrap();
    assert_eq!(g.unread(UMBRIA, None), 0);
    // Whoever takes the region next does not inherit the letters.
    g.unseat(UMBRIA);
    g.seat(UMBRIA, "Lucia", false).unwrap();
    assert!(g.view(UMBRIA).messages.is_empty());
}

#[test]
fn conversations_are_saved_with_the_game_and_keep_their_newest_messages() {
    let (w, mut g) = campaign();
    // Campaigns from before messages load without them.
    let old = serde_json::to_value(&g).unwrap();
    assert!(old.get("messages").is_none());
    let mut back: Game = serde_json::from_value(old).unwrap();
    back.migrate(&w).unwrap();
    assert!(back.messages.is_empty() && back.version == SAVE_VERSION);
    write(&w, &mut g, TOSCANA, UMBRIA, "First").unwrap();
    for n in 0..KEPT + 3 {
        let (a, b) = if n % 2 == 0 {
            (LAZIO, UMBRIA)
        } else {
            (UMBRIA, LAZIO)
        };
        write(&w, &mut g, a, b, &format!("Letter {n}")).unwrap();
    }
    assert_eq!(g.conversation(LAZIO, UMBRIA).count(), KEPT);
    let first = g.conversation(UMBRIA, LAZIO).next().unwrap();
    assert_eq!(first.text, "Letter 3");
    assert_eq!(g.conversation(TOSCANA, UMBRIA).count(), 1);
    let mut back: Game = serde_json::from_str(&serde_json::to_string(&g).unwrap()).unwrap();
    back.migrate(&w).unwrap();
    assert_eq!(back.messages, g.messages);
    let last = if KEPT.is_multiple_of(2) {
        LAZIO
    } else {
        UMBRIA
    };
    let other = LAZIO + UMBRIA - last;
    assert!(write(&w, &mut back, last, other, "Again").is_err());
    back.messages[0].to = 20;
    assert!(back.migrate(&w).is_err());
}
