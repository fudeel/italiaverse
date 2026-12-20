use std::fmt::Write;
pub fn icon(id: &str) -> String {
    format!(
        r##"<svg class="ico" aria-hidden="true" viewBox="0 0 24 24"><use href="#i-{id}"/></svg>"##
    )
}
pub fn crest(r: usize) -> String {
    let color = super::map::PALETTE[r];
    format!(
        r##"<svg class="crest" viewBox="0 0 60 68"><path fill="{color}" stroke="url(#metal)" stroke-width="3" d="M4 5Q17 9 30 3Q44 9 56 5L54 37Q53 55 30 65Q7 55 6 37Z"/><path fill="#061321" opacity=".37" d="M6 7Q17 10 30 5Q44 10 54 7L52 37Q51 54 30 62Q9 54 8 37Z"/><path stroke="#f8d992" stroke-width="1" opacity=".85" fill="none" d="M9 10Q18 14 30 8Q43 14 51 10L50 37Q49 52 30 60Q11 52 10 37Z"/><use href="#eagle" x="9" y="12" width="42" height="42" fill="url(#metal)"/></svg>"##
    )
}
pub fn definitions() -> String {
    let mut s = String::from(
        r##"<svg style="position:absolute;width:0;height:0" xmlns="http://www.w3.org/2000/svg"><defs>
 <linearGradient id="metal" x2=".28" y2="1"><stop stop-color="#ffe4a0"/><stop offset=".27" stop-color="#deae54"/><stop offset=".5" stop-color="#fff0b0"/><stop offset="1" stop-color="#ad752c"/></linearGradient>
 <symbol id="eagle" viewBox="0 0 48 48"><path d="M24 13Q26 8 21 9L18 10Q18 4 25 6L29 5L27 8L29 15Q36 16 45 4L43 12L37 17L46 13L43 19L35 23L45 20L40 26L32 27L39 29L35 32L29 27L28 30L34 36L31 37L26 33L31 41L24 45L17 41L22 33L17 37L14 36L20 30L19 27L13 32L9 29L16 27L8 26L3 20L13 23L5 19L2 13L11 17L5 12L3 4Q13 17 20 15Z"/></symbol>
 <symbol id="emblem" viewBox="0 0 84 78"><g fill="url(#metal)">"##,
    );
    for side in ["", "translate(84 0) scale(-1 1)"] {
        write!(
            s,
            r#"<g transform="{side}"><path d="M46 74Q5 65 11 22Q9 61 46 72Z"/>"#
        )
        .unwrap();
        for i in 0..10 {
            let t = i as f32 * 0.14;
            let x = 10. + 32. * (1. - t.cos());
            let y = 21. + 48. * t.sin();
            write!(s,r#"<path transform="translate({x} {y}) rotate({})" d="M0 5Q-10 0 -7-8Q-1-4 0 5Q1-5 5-7Q7-1 0 5Z"/>"#,-i*7).unwrap()
        }
        s += "</g>"
    }
    s += r##"<path d="M24 7L32 12L35 4L42 11L49 4L52 12L60 7L56 18H28Z"/>
 <path stroke="url(#metal)" stroke-width="4" fill="ivory" d="M21 22H63V41Q63 55 42 65Q21 55 21 41Z"/>
 <path fill="#127052" d="M23 24H36V59Q23 50 23 41Z"/><path fill="#b8322b" d="M61 24H48V59Q61 50 61 41Z"/>
 </g></symbol>"##;
    let icons = [
        (
            "swords",
            r#"<path fill="currentColor" stroke="none" d="M2 1L7 3L19 16L16 19L3 7ZM22 1L21 7L15 13L12 10L17 3ZM9 13L12 16L7 20L4 17Z"/><path stroke-width="2.4" d="M14 20L20 14M4 14L10 20M18 18L22 22M6 18L2 22"/>"#,
        ),
        (
            "coins",
            r#"<g fill="currentColor" stroke="none"><ellipse cx="9" cy="5" rx="7.5" ry="3"/><path d="M1.5 7Q9 12 16.5 7V10Q9 15 1.5 10ZM1.5 12Q6 15 10 14L10 17Q5 18 1.5 15ZM1.5 17Q6 20 10 19L12 22Q5 23 1.5 20Z"/><circle cx="17.5" cy="16.5" r="6"/></g><circle cx="17.5" cy="16.5" r="4.3" stroke="rgb(103,67,27)" stroke-width=".9"/>"#,
        ),
        (
            "people",
            r#"<g fill="currentColor" stroke="none"><circle cx="5" cy="9" r="3"/><circle cx="19" cy="9" r="3"/><circle cx="12" cy="6.5" r="4"/><path d="M5 21Q4 12 12 12Q20 12 19 21ZM0 19Q-1 12 7 13Q4 15 4 19ZM24 19Q25 12 17 13Q20 15 20 19Z"/></g>"#,
        ),
        (
            "crown",
            r#"<path fill="currentColor" d="M4 16L2 6L8 11L12 4L16 11L22 6L20 16Z"/><path d="M5 20H19"/>"#,
        ),
        (
            "bank",
            r#"<path fill="currentColor" d="M1 8L12 2L23 8Z"/><path stroke-width="2.3" d="M5 11V17M10 11V17M14 11V17M19 11V17M2 21H22"/>"#,
        ),
        (
            "flag",
            r#"<path d="M5 22V2"/><path fill="currentColor" d="M5 4C12 0 13 9 21 4V14C14 19 13 10 5 14Z"/>"#,
        ),
        (
            "scroll",
            r#"<path d="M6 16V4Q6 1 3 2Q1 3 2 7H6M4 2H17Q20 2 20 5V20Q20 22 17 22H5Q2 22 2 17H16Q16 22 19 22M10 7H16M10 11H15"/>"#,
        ),
        (
            "horn",
            r#"<path fill="currentColor" d="M3 9H8L20 3V19L8 14H3ZM7 14L10 21L13 20L10 14"/>"#,
        ),
        (
            "settings",
            r#"<path d="M3 5H8M13 5H21M3 12H14M19 12H21M3 19H6M11 19H21"/><circle cx="10.5" cy="5" r="2.4"/><circle cx="16.5" cy="12" r="2.4"/><circle cx="8.5" cy="19" r="2.4"/>"#,
        ),
        ("chev", r#"<path d="M6 9L12 15L18 9"/>"#),
        ("right", r#"<path d="M9 6L15 12L9 18"/>"#),
        ("plus", r#"<path d="M5 12H19M12 5V19"/>"#),
        ("minus", r#"<path d="M5 12H19"/>"#),
        ("close", r#"<path d="M5 5L19 19M19 5L5 19"/>"#),
        (
            "calendar",
            r#"<rect x="3" y="5" width="18" height="16" rx="2"/><path d="M7 3V7M17 3V7M3 10H21M7 14H10M14 14H17M7 18H10"/>"#,
        ),
        ("play", r#"<path fill="currentColor" d="M6 4V20L20 12Z"/>"#),
        ("pause", r#"<path stroke-width="4" d="M8 5V19M16 5V19"/>"#),
        (
            "fast",
            r#"<path fill="currentColor" d="M2 5V19L11 12ZM12 5V19L21 12Z"/>"#,
        ),
        (
            "focus",
            r#"<circle cx="12" cy="12" r="7"/><path d="M12 1V6M12 18V23M1 12H6M18 12H23"/><circle cx="12" cy="12" r="1" fill="currentColor"/>"#,
        ),
        (
            "map",
            r#"<path d="M2 5L9 2L15 5L22 2V19L15 22L9 19L2 22ZM9 2V19M15 5V22"/>"#,
        ),
        (
            "heart",
            r#"<path fill="currentColor" d="M12 21L3 12C-2 5 7 0 12 7C17 0 26 5 21 12Z"/>"#,
        ),
        (
            "jobs",
            r#"<rect x="2" y="7" width="20" height="14" rx="2"/><path d="M8 7V3H16V7M2 12Q12 16 22 12M12 12V16"/>"#,
        ),
        (
            "tax",
            r#"<path d="M5 20L19 4"/><circle cx="6" cy="7" r="3"/><circle cx="18" cy="17" r="3"/>"#,
        ),
        (
            "happy",
            r#"<circle cx="12" cy="12" r="9.5"/><path d="M8 14Q12 20 16 14M9 9V10M15 9V10"/>"#,
        ),
        (
            "search",
            r#"<circle cx="10" cy="10" r="7"/><path d="M15 15L22 22"/>"#,
        ),
        (
            "star",
            r#"<path fill="currentColor" d="M12 2L15 9L22 9L16 14L18 21L12 17L6 21L8 14L2 9L9 9Z"/>"#,
        ),
        (
            "shield",
            r#"<path d="M3 4L12 2L21 4V11Q21 18 12 22Q3 18 3 11Z"/><path fill="currentColor" d="M12 3V21Q20 17 20 11V5Z"/>"#,
        ),
        (
            "book",
            r#"<path d="M12 6Q8 3 2 4V19Q8 18 12 21Q16 18 22 19V4Q16 3 12 6V21"/>"#,
        ),
        (
            "clock",
            r#"<circle cx="12" cy="12" r="9.5"/><path d="M12 6V12L16 15"/>"#,
        ),
        (
            "branch",
            r#"<path d="M3 22L21 2"/><path fill="currentColor" d="M7 17Q0 14 4 8Q8 9 7 17M11 13Q6 8 11 3Q14 7 11 13M8 17Q15 15 17 19Q12 23 8 17M13 12Q19 9 22 13Q18 17 13 12M16 8Q16 2 22 2Q22 8 16 8Z"/>"#,
        ),
        (
            "layers",
            r#"<path d="M2 7L12 2L22 7L12 12ZM2 12L12 17L22 12M2 17L12 22L22 17"/>"#,
        ),
    ];
    for (k, path) in icons {
        write!(s,r#"<symbol id="i-{k}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">{path}</symbol>"#).unwrap()
    }
    s += "</defs></svg>";
    s
}
