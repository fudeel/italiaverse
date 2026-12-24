//! The language files: complete, plain and used, and texts that change language with the reader.
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use versalis::{
    geo::{REGIONS, World},
    language::{self, Language},
    t,
};

/// A file as `section.key` with its text, or its two texts for one and for other numbers.
fn texts(code: &str) -> BTreeMap<String, Vec<String>> {
    let file: Value =
        serde_json::from_str(&read(&format!("languages/{code}.json"))).expect("A language in JSON");
    let mut out = BTreeMap::new();
    for (section, list) in file.as_object().unwrap() {
        if section == "forms" {
            continue;
        }
        for (key, v) in list.as_object().unwrap() {
            // The host takes a section with this key for a pair of texts.
            assert_ne!(key, "other", "{code} {section}");
            let list = match v {
                Value::String(s) => vec![s.clone()],
                _ => {
                    assert_eq!(v.as_object().unwrap().len(), 2, "{code} {section}.{key}");
                    ["one", "other"]
                        .map(|k| v[k].as_str().unwrap().into())
                        .into()
                }
            };
            out.insert(format!("{section}.{key}"), list);
        }
    }
    out
}
fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"))
}
/// The languages in the folder besides English.
fn others() -> Vec<String> {
    let files = std::fs::read_dir("languages").unwrap().flatten();
    let codes = files.map(|f| f.path().file_stem().unwrap().to_str().unwrap().to_owned());
    codes.filter(|c| c != "en").collect()
}
/// What stands between the braces of the texts: numbers of parts and their forms.
fn parts(texts: &[String]) -> BTreeSet<(String, String)> {
    let inside = texts.iter().flat_map(|s| s.split('{').skip(1));
    inside
        .map(|s| s.split_once('}').expect("An open brace").0)
        .map(|s| s.split_once('|').unwrap_or((s, "")))
        .map(|(n, form)| (n.into(), form.into()))
        .collect()
}
fn numbers(texts: &[String]) -> BTreeSet<String> {
    parts(texts).into_iter().map(|p| p.0).collect()
}
fn sources(folder: &Path, out: &mut String) {
    for file in std::fs::read_dir(folder).unwrap().flatten() {
        let path = file.path();
        if path.is_dir() {
            sources(&path, out)
        } else if path
            .extension()
            .is_some_and(|x| ["rs", "js", "html"].iter().any(|y| x == *y))
        {
            *out += &std::fs::read_to_string(path).unwrap()
        }
    }
}
fn language(code: &str) -> &'static Language {
    language::all().iter().find(|l| l.code == code).unwrap()
}

#[test]
fn every_language_is_complete() {
    let english = texts("en");
    assert!(others().contains(&"it".to_owned()));
    for code in others() {
        let own = texts(&code);
        let missing: Vec<_> = english.keys().filter(|k| !own.contains_key(*k)).collect();
        assert!(missing.is_empty(), "{code} has no {missing:?}");
        let extra: Vec<_> = own.keys().filter(|k| !english.contains_key(*k)).collect();
        assert!(
            extra.is_empty(),
            "{code} has {extra:?} and English does not"
        );
        for (key, list) in &own {
            assert_eq!(numbers(list), numbers(&english[key]), "{code} {key}");
        }
    }
}
/// The game puts texts into pages, attributes and SVG as they are.
#[test]
fn texts_hold_no_markup() {
    for code in others().iter().map(String::as_str).chain(["en"]) {
        for (key, list) in texts(code) {
            for s in list {
                let space = key == "language.thousands";
                assert!(
                    space || !s.is_empty() && s.trim() == s,
                    "{code} {key}: {s:?}"
                );
                let wrong = |c: char| "<>&\"'".contains(c) || c.is_control();
                assert!(!s.contains(wrong), "{code} {key}: {s}");
            }
        }
    }
}
#[test]
fn every_text_has_a_use_and_every_use_a_text() {
    let mut code = String::new();
    sources(Path::new("src"), &mut code);
    sources(Path::new("web"), &mut code);
    let plain = |s: &str| {
        let ok = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || "_.".contains(c);
        s.split_once('.')
            .is_some_and(|(a, b)| !a.is_empty() && !b.is_empty())
            && s.chars().all(ok)
    };
    // "section.key" in Rust and JavaScript, {{section.key}} in a page.
    let quoted = code.split('"').filter(|s| plain(s));
    let braces = code
        .split("{{")
        .skip(1)
        .filter_map(|s| Some(s.split_once("}}")?.0));
    let mut used: BTreeSet<String> = quoted
        .chain(braces.filter(|s| plain(s)))
        .map(Into::into)
        .collect();
    // The two keys that scripts put together, and the one that only the browser reads.
    let counts = code.split("count(\"").skip(1);
    let counts = counts.map(|s| format!("count.{}", s.split_once('"').unwrap().0));
    used.extend(counts.filter(|s| plain(s)));
    used.extend(["one", "two", "few", "many", "other"].map(|n| format!("pages.nth_{n}")));
    used.insert("language.locale".into());
    let english = texts("en");
    let sections: BTreeSet<&str> = english
        .keys()
        .map(|k| k.split_once('.').unwrap().0)
        .collect();
    let unused: Vec<_> = english.keys().filter(|k| !used.contains(*k)).collect();
    assert!(unused.is_empty(), "Nothing shows {unused:?}");
    let missing: Vec<_> = used
        .iter()
        .filter(|k| sections.contains(k.split_once('.').unwrap().0) && !english.contains_key(*k))
        .filter(|k| *k != "pages.nth_")
        .collect();
    assert!(missing.is_empty(), "No text for {missing:?}");
}
/// Articles and prepositions change with the name of a region.
#[test]
fn forms_know_every_region() {
    let world = World::new(include_str!("../data/italy.topo.json"));
    for code in others() {
        let file: Value = serde_json::from_str(&read(&format!("languages/{code}.json"))).unwrap();
        let forms = &file["forms"];
        for (key, list) in texts(&code) {
            for (_, form) in parts(&list) {
                let known = form.is_empty() || form == "lower" || !forms[&form].is_null();
                assert!(known, "{code} {key} asks for the form {form}");
            }
        }
        for (form, names) in forms.as_object().into_iter().flatten() {
            for region in REGIONS {
                assert!(names[region].is_string(), "{code} {form} {region}");
            }
            // Some cities have an article too.
            let odd = |name: &&String| {
                let city = || {
                    world
                        .places
                        .iter()
                        .any(|p| p.city().replace('\'', "’") == name.replace('\'', "’"))
                };
                *name != "*" && !REGIONS.contains(&name.as_str()) && !city()
            };
            let odd: Vec<_> = names.as_object().unwrap().keys().filter(odd).collect();
            assert!(odd.is_empty(), "{code} {form} {odd:?}");
        }
    }
}

#[test]
fn a_stored_text_follows_its_reader() {
    // Each test has its own thread, and the voice belongs to the thread.
    language::speak_coded();
    let name = "Zoe";
    let text = t!("game.joined_peacefully", "Roma", REGIONS[0]);
    let mixed = format!("{name} · {text} · {}", language::number(-1234567));
    let (en, it) = (language("en"), language("it"));
    assert_eq!(
        en.read(&mixed),
        "Zoe · Roma joined Piemonte peacefully · −1,234,567"
    );
    assert_eq!(
        it.read(&mixed),
        "Zoe · Roma si è unita pacificamente al Piemonte · −1.234.567"
    );
    // One text inside another, and the version for a single thing.
    let one = t!("siege.troops_left", 1);
    let inner = t!("word.missing", one);
    assert_eq!(en.read(&inner), "Missing 1 troop left.");
    assert_eq!(it.read(&t!("siege.troops_left", 2)), "2 unità rimaste");
    // An answer of the host, whatever its shape.
    let mut answer = json!({"events":[{"message":text,"at":5}],"name":name});
    it.translate(&mut answer);
    assert_eq!(
        answer,
        json!({"events":[{"message":"Roma si è unita pacificamente al Piemonte","at":5}],"name":"Zoe"})
    );
    // Old saves hold finished texts, and a broken code never stops a game.
    assert_eq!(it.read("Roma joined Piemonte"), "Roma joined Piemonte");
    for broken in [
        "\u{2}",
        "\u{2}game.joined",
        "\u{2}no.such\u{1f}a\u{3}",
        "\u{2}#\u{1f}x\u{3}",
    ] {
        it.read(broken);
    }
}
#[test]
fn threads_speak_their_own_language() {
    assert_eq!(t!("word.gold"), "Gold");
    language::speak("it");
    assert_eq!(t!("word.gold"), "Oro");
    assert_eq!(language::number(12345), "12.345");
    assert_eq!(language::decimal(1.25, 1), "1,2");
    let other = std::thread::spawn(|| t!("word.gold").to_owned());
    assert_eq!(other.join().unwrap(), "Gold");
    language::speak("no such language");
    assert_eq!(t!("word.gold"), "Oro");
}
#[test]
fn readers_get_the_language_they_ask_for() {
    let ask = |cookies, accepted| &*language::preferred(cookies, accepted).code;
    assert_eq!(ask("", ""), "en");
    assert_eq!(ask("", "it-IT,it;q=0.9,en;q=0.8"), "it");
    assert_eq!(ask("", "IT"), "it");
    assert_eq!(ask("", "en;q=0.5, it;q=0.9"), "it");
    assert_eq!(ask("", "it;q=0, en"), "en");
    // Nobody wrote this language yet, and the next wish is Italian.
    assert_eq!(ask("", "xx-YY, it-CH;q=0.4"), "it");
    assert_eq!(ask("", "xx"), "en");
    // The choice on a page wins, unless it is not a language.
    assert_eq!(ask("iv=1; language=en", "it"), "en");
    assert_eq!(ask("language=it; iv=1", "en"), "it");
    assert_eq!(ask("language=../../etc", "it"), "it");
}
#[test]
fn pages_carry_their_texts() {
    let html = "<html lang=\"{{lang}}\"><b title=\"{{word.gold}}\">{{word.save}}</b><script>{{words}}</script>";
    let page = language("it").page(html, &["word"]);
    assert!(page.starts_with("<html lang=\"it\"><b title=\"Oro\">Salva</b><script>{"));
    let words = page.split_once("<script>").unwrap().1;
    let words: Value = serde_json::from_str(words.strip_suffix("</script>").unwrap()).unwrap();
    assert_eq!(words["word"]["gold"], "Oro");
    assert_eq!(words["languages"], json!({"en":"English","it":"Italiano"}));
    assert!(words["forms"].is_null(), "Only the sections of the page");
}
