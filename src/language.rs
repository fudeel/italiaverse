//! The words that people read. Each language has one file in `languages/`, and `t!` finds a
//! text there by its key. English is complete. What another language leaves out shows in English.
//!
//! The host speaks to people of many languages at once and writes events into saves. It keeps
//! its texts `coded`: the key and the parts instead of the words. `read` turns them into the
//! language of whoever reads them, also years later.
use serde_json::{Map, Value};
use std::{
    borrow::Cow,
    cell::Cell,
    collections::{BTreeMap, HashMap},
    fmt::{Display, Write},
    sync::OnceLock,
};

/// A text by its key in the language files, with its parts in the order of `{0}`, `{1}`.
#[macro_export]
macro_rules! t {
    ($key:literal) => {
        $crate::language::word($key)
    };
    ($key:literal, $($part:expr),+ $(,)?) => {
        $crate::language::say($key, &[$(&$part as &dyn std::fmt::Display),+])
    };
}

const FILES: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/languages.rs"));
/// The language that is always complete, first in the list.
const ENGLISH: usize = 0;
/// Text as a key and its parts. No name or message that a person types can hold these.
const OPEN: char = '\u{2}';
pub const NEXT: char = '\u{1f}';
pub const CLOSE: char = '\u{3}';
/// Coded in place of a key, for a whole number that each language groups in its own way.
const NUMBER: &str = "#";

/// A text, or two of them: for exactly one thing and for any other number of things.
struct Text {
    one: Option<&'static str>,
    other: &'static str,
}
pub struct Language {
    /// The name of the file, such as `it`. Browsers use the same codes.
    pub code: String,
    /// Everything in the file, laid over English.
    all: Value,
    texts: HashMap<String, Text>,
}
impl Language {
    fn new(code: &str, all: Value) -> Self {
        let mut texts = HashMap::new();
        for (section, list) in all.as_object().into_iter().flatten() {
            for (name, value) in list.as_object().into_iter().flatten() {
                let text = |v: &Value| v.as_str().map(|s| &*s.to_owned().leak());
                let entry = Text {
                    one: text(&value["one"]),
                    other: text(value).or(text(&value["other"])).unwrap_or(""),
                };
                texts.insert(format!("{section}.{name}"), entry);
            }
        }
        Self {
            code: code.to_owned(),
            all,
            texts,
        }
    }
    /// What the language calls itself.
    pub fn name(&self) -> &str {
        self.word("language.name")
    }
    /// A text without parts.
    pub fn word(&self, key: &'static str) -> &'static str {
        self.text(key).map_or(key, |t| t.other)
    }
    fn text(&self, key: &str) -> Option<&Text> {
        self.texts.get(key)
    }
    /// The sections of the file that a page needs, all without a list, and the names of the
    /// languages.
    fn words(&self, sections: &[&str]) -> String {
        let all = self.all.as_object().unwrap().iter();
        let keep = all.filter(|(name, _)| sections.is_empty() || sections.contains(&name.as_str()));
        let mut words: Map<_, _> = keep.map(|(k, v)| (k.clone(), v.clone())).collect();
        let names = LANGUAGES.get().into_iter().flatten();
        let names = names.map(|l| (l.code.clone(), l.name().into())).collect();
        words.insert("languages".into(), Value::Object(names));
        Value::Object(words).to_string()
    }
    /// A page in this language. `{{section.key}}` stands for a text, `{{lang}}` for the code of
    /// the language and `{{words}}` for the texts that the scripts of the page show.
    pub fn page(&self, html: &str, sections: &[&str]) -> String {
        let mut parts = html.split("{{");
        let mut out = parts.next().unwrap_or_default().to_owned();
        for part in parts {
            let (key, rest) = part.split_once("}}").expect("Unfinished text in a page");
            match key {
                "lang" => out += &self.code,
                // Nothing in a text can end the element that holds the words.
                "words" => out += &self.words(sections).replace('<', "\\u003c"),
                key => {
                    let text = self.text(key).map_or(key, |t| t.other);
                    out += &text
                        .replace('&', "&amp;")
                        .replace('<', "&lt;")
                        .replace('"', "&quot;")
                }
            }
            out += rest
        }
        out
    }
    /// Put the parts where the text asks for them. `{0|of}` takes the first part in a form
    /// that the file lists under `forms`, and `{0|lower}` in small letters.
    fn fill(&self, text: &Text, parts: &[Cow<str>]) -> String {
        let single = parts.first().is_some_and(|n| n == "1");
        let mut rest = text.one.filter(|_| single).unwrap_or(text.other);
        let mut out = String::with_capacity(rest.len() + 16);
        while let Some((before, (inside, after))) = rest
            .split_once('{')
            .and_then(|(a, b)| Some((a, b.split_once('}')?)))
        {
            out += before;
            let (n, form) = inside.split_once('|').unwrap_or((inside, ""));
            let part = n.parse::<usize>().ok().and_then(|n| parts.get(n));
            let part = part.map_or("", |p| p);
            match form {
                "" => out += part,
                "lower" => out += &part.to_lowercase(),
                form => {
                    let part = self.form(form, part);
                    // A sentence can begin with a name and its article.
                    let mut letters = part.chars();
                    match letters.next().filter(|_| out.is_empty()) {
                        Some(first) => out.extend(first.to_uppercase().chain(letters)),
                        None => out += &part,
                    }
                }
            }
            rest = after;
        }
        out + rest
    }
    fn form(&self, form: &str, name: &str) -> String {
        let forms = &self.all["forms"][form];
        match (forms[name].as_str(), forms["*"].as_str()) {
            (Some(text), _) => text.into(),
            (_, Some(text)) => text.replace("{0}", name),
            _ => name.into(),
        }
    }
    fn number(&self, v: i64) -> String {
        let digits = v.unsigned_abs().to_string();
        let mut out = String::from(if v < 0 { "−" } else { "" });
        for (i, c) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i).is_multiple_of(3) {
                out += self.word("language.thousands")
            }
            out.push(c)
        }
        out
    }
    /// Coded text in this language. Anything else stays as it is.
    pub fn read<'a>(&self, text: &'a str) -> Cow<'a, str> {
        if !text.contains(OPEN) {
            return Cow::Borrowed(text);
        }
        let mut out = String::new();
        let mut rest = text;
        while let Some((before, coded)) = rest.split_once(OPEN) {
            out += before;
            let Some((text, after)) = self.decode(coded) else {
                rest = coded;
                continue;
            };
            out += &text;
            rest = after;
        }
        Cow::Owned(out + rest)
    }
    /// The text whose code starts here, and what follows it.
    fn decode<'a>(&self, coded: &'a str) -> Option<(String, &'a str)> {
        let mut parts = vec![];
        let (mut from, mut depth) = (0, 0);
        for (i, c) in coded.char_indices() {
            match c {
                OPEN => depth += 1,
                CLOSE if depth > 0 => depth -= 1,
                NEXT | CLOSE if depth == 0 => {
                    parts.push(&coded[from..i]);
                    from = i + 1;
                    if c == CLOSE {
                        let key = parts.remove(0);
                        if key == NUMBER {
                            return Some((
                                self.number(parts.first()?.parse().ok()?),
                                &coded[from..],
                            ));
                        }
                        let parts: Vec<_> = parts.into_iter().map(|p| self.read(p)).collect();
                        // A save from a newer version can hold a text that is not here.
                        let text = self.text(key)?;
                        return Some((self.fill(text, &parts), &coded[from..]));
                    }
                }
                _ => (),
            }
        }
        None
    }
    /// Every text inside an answer of the host, in this language.
    pub fn translate(&self, v: &mut Value) {
        match v {
            Value::String(s) => {
                if let Cow::Owned(text) = self.read(s) {
                    *s = text
                }
            }
            Value::Array(list) => list.iter_mut().for_each(|v| self.translate(v)),
            Value::Object(map) => map.values_mut().for_each(|v| self.translate(v)),
            _ => (),
        }
    }
}

static LANGUAGES: OnceLock<Vec<Language>> = OnceLock::new();
/// Every language, English first.
pub fn all() -> &'static [Language] {
    LANGUAGES.get_or_init(|| gather(vec![]))
}
/// Add files to the ones in the program, or change some of their texts, before the first use.
pub fn configure(files: Vec<(String, String)>) {
    let _ = LANGUAGES.set(gather(files));
}
fn gather(files: Vec<(String, String)>) -> Vec<Language> {
    let own = FILES.iter().map(|&(code, text)| (code.into(), text.into()));
    let mut found: BTreeMap<String, Value> = BTreeMap::new();
    for (code, text) in own.chain(files) {
        let file = serde_json::from_str(text.trim_start_matches('\u{feff}'))
            .unwrap_or_else(|e| panic!("Cannot read the language {code}: {e}"));
        lay(found.entry(code).or_insert(Value::Null), file);
    }
    let english = found.remove("en").expect("Missing languages/en.json");
    let mut list = vec![Language::new("en", english.clone())];
    for (code, file) in found {
        let mut whole = english.clone();
        // English needs no forms, and another language has its own or none.
        whole["forms"] = Value::Object(Map::new());
        lay(&mut whole, file);
        list.push(Language::new(&code, whole));
    }
    list
}
/// Lay one file over another.
fn lay(under: &mut Value, over: Value) {
    match (under, over) {
        // Two texts of a file, for one and for other numbers, belong together.
        (Value::Object(a), Value::Object(b)) if !b.contains_key("other") => {
            for (k, v) in b {
                lay(a.entry(k).or_insert(Value::Null), v)
            }
        }
        (a, b) => *a = b,
    }
}
/// Whether all the texts inside a stored text still exist.
pub fn readable(text: &str) -> bool {
    !all()[ENGLISH].read(text).contains(CLOSE)
}
/// Files next to the program add a language without a new build.
#[cfg(not(target_arch = "wasm32"))]
pub fn load_files() {
    let folder = std::fs::read_dir("languages").into_iter().flatten();
    let files = folder.flatten().filter_map(|file| {
        let path = file.path();
        let code = path.file_stem()?.to_str()?.to_lowercase();
        path.extension().is_some_and(|x| x == "json").then(|| {
            (
                code,
                std::fs::read_to_string(&path).expect("Cannot read a language"),
            )
        })
    });
    configure(files.collect())
}

/// The language that a browser asks for: the one picked on a page, then its own settings.
pub fn preferred(cookies: &str, accepted: &str) -> &'static Language {
    let find = |code: &str| {
        let code = code.trim().to_lowercase();
        // Someone who reads Swiss Italian gets Italian.
        let short = code.split('-').next().unwrap().to_owned();
        let exact = all().iter().find(|l| l.code == code);
        exact.or_else(|| all().iter().find(|l| l.code == short))
    };
    let picked = cookies
        .split(';')
        .find_map(|c| c.trim().strip_prefix("language="));
    if let Some(language) = picked.and_then(find) {
        return language;
    }
    let mut wishes: Vec<(f32, &str)> = accepted
        .split(',')
        .map(|wish| {
            let (code, rank) = wish.split_once(";q=").unwrap_or((wish, "1"));
            (rank.trim().parse().unwrap_or(0.), code)
        })
        .filter(|(rank, _)| *rank > 0.)
        .collect();
    wishes.sort_by(|a, b| b.0.total_cmp(&a.0));
    wishes
        .iter()
        .find_map(|(_, code)| find(code))
        .unwrap_or(&all()[ENGLISH])
}

/// How the texts of this thread come out.
#[derive(Clone, Copy)]
enum Voice {
    Language(usize),
    Coded,
}
thread_local! {
    static VOICE: Cell<Voice> = const { Cell::new(Voice::Language(ENGLISH)) };
}
/// From now on this thread writes texts that `read` puts into any language.
pub fn speak_coded() {
    VOICE.set(Voice::Coded)
}
/// Coded texts from this work alone, for something that people with different languages read.
pub fn coded<T>(work: impl FnOnce() -> T) -> T {
    let before = VOICE.replace(Voice::Coded);
    let done = work();
    VOICE.set(before);
    done
}
pub fn speak(code: &str) {
    if let Some(n) = all().iter().position(|l| l.code == code) {
        VOICE.set(Voice::Language(n))
    }
}
/// The language of this thread, English for coded texts.
pub fn current() -> &'static Language {
    match VOICE.get() {
        Voice::Language(n) => &all()[n],
        Voice::Coded => &all()[ENGLISH],
    }
}

/// A text without parts. Use `t!`.
pub fn word(key: &'static str) -> &'static str {
    static CODED: OnceLock<HashMap<&str, &str>> = OnceLock::new();
    match VOICE.get() {
        Voice::Language(_) => current().word(key),
        Voice::Coded => {
            let code = |key: &'static String| {
                let text: &'static str = format!("{OPEN}{key}{CLOSE}").leak();
                (key.as_str(), text)
            };
            let texts = CODED.get_or_init(|| all()[ENGLISH].texts.keys().map(code).collect());
            texts.get(key).copied().unwrap_or(key)
        }
    }
}
/// A text with parts. Use `t!`.
pub fn say(key: &str, parts: &[&dyn Display]) -> String {
    if let Voice::Coded = VOICE.get() {
        let mut out = format!("{OPEN}{key}");
        for part in parts {
            write!(out, "{NEXT}{part}").unwrap()
        }
        out.push(CLOSE);
        return out;
    }
    let parts: Vec<Cow<str>> = parts.iter().map(|p| p.to_string().into()).collect();
    current()
        .text(key)
        .map_or(key.into(), |text| current().fill(text, &parts))
}
/// A whole number with its digits in groups.
pub fn number(v: i64) -> String {
    match VOICE.get() {
        Voice::Language(_) => current().number(v),
        Voice::Coded => format!("{OPEN}{NUMBER}{NEXT}{v}{CLOSE}"),
    }
}
/// A number with a few decimals.
pub fn decimal(v: f64, places: usize) -> String {
    format!("{v:.places$}").replace('.', current().word("language.decimal"))
}
