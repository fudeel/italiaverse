use std::fmt::Write;
/// Icons of the goods, in the order of the catalog.
pub const GOOD_ICONS: [&str; 8] = [
    "food", "wood", "stone", "oil", "iron", "bullion", "chip", "silicon",
];
pub fn icon(id: &str) -> String {
    format!(
        r##"<svg class="ico" aria-hidden="true" viewBox="0 0 24 24"><use href="#i-{id}"/></svg>"##
    )
}
pub fn crest(r: usize) -> String {
    let color = super::map::PALETTE[r];
    let code = crate::geo::CAPITALS[r];
    format!(
        r##"<svg class="crest" viewBox="0 0 52 52"><rect x="1" y="1" width="50" height="50" rx="13" fill="#122d42" stroke="{color}" stroke-width="2"/><text x="26" y="31" font-size="21" font-family="DM" font-weight="800" text-anchor="middle" fill="#f3faff">{code}</text><path d="M11 40h10" stroke="#17cb9a" stroke-width="3"/><path d="M21 40h10" stroke="white" stroke-width="3"/><path d="M31 40h10" stroke="#fd6977" stroke-width="3"/></svg>"##
    )
}
pub fn definitions() -> String {
    let mut s = String::from(
        r#"<svg style="position:absolute;width:0;height:0" xmlns="http://www.w3.org/2000/svg"><defs>"#,
    );
    let icons = [
        (
            "trophy",
            r#"<path d="M6 3H18V8C18 13 15 16 12 16S6 13 6 8ZM6 5H2V7Q2 12 8 13M18 5H22V7Q22 12 16 13M12 16V20M7 21H17"/>"#,
        ),
        (
            "truck",
            r#"<path d="M3 17H2V5H15V17H9M15 9H19L22 13V17H21"/><circle cx="6" cy="17" r="2.5"/><circle cx="18" cy="17" r="2.5"/>"#,
        ),
        (
            "chart",
            r#"<path d="M3 20V4M3 20H22M7 15l4-6 4 3 6-8M16 4h5v5"/>"#,
        ),
        (
            "globe",
            r#"<circle cx="12" cy="12" r="10"/><ellipse cx="12" cy="12" rx="4" ry="10"/><path d="M2 12h20"/>"#,
        ),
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
            "mail",
            r#"<rect x="2" y="5" width="20" height="15" rx="2.5"/><path d="M3 7L12 14L21 7"/>"#,
        ),
        (
            "horn",
            r#"<path fill="currentColor" d="M3 9H8L20 3V19L8 14H3ZM7 14L10 21L13 20L10 14"/>"#,
        ),
        (
            "settings",
            r#"<path d="M3 5H8M13 5H21M3 12H14M19 12H21M3 19H6M11 19H21"/><circle cx="10.5" cy="5" r="2.4"/><circle cx="16.5" cy="12" r="2.4"/><circle cx="8.5" cy="19" r="2.4"/>"#,
        ),
        (
            "alert",
            r#"<path d="M12 2L23 21H1Z"/><path stroke-width="2.4" d="M12 9V14M12 17.5V18"/>"#,
        ),
        (
            "keys",
            r#"<rect x="1" y="6" width="22" height="13" rx="2"/><path d="M5 10H6M9 10H10M13 10H14M18 10H19M7 15H17"/>"#,
        ),
        (
            "food",
            r##"<path stroke="#f2cf63" d="M12 22V8"/><path fill="#f2cf63" stroke="none" d="M12 9Q8 6 12 1Q16 6 12 9ZM11 14Q5 13 5 7Q11 8 11 14ZM13 14Q19 13 19 7Q13 8 13 14ZM11 20Q5 19 5 13Q11 14 11 20ZM13 20Q19 19 19 13Q13 14 13 20Z"/>"##,
        ),
        (
            "wood",
            r##"<path fill="#a8703f" stroke="none" d="M5 6H19V18H5Z"/><ellipse cx="19" cy="12" rx="3" ry="6" fill="#e3b27c" stroke="none"/><ellipse cx="19" cy="12" rx="1.3" ry="2.8" fill="none" stroke="#a8703f"/><path stroke="#7d4f28" d="M5 10H13M3 14H11"/><ellipse cx="5" cy="12" rx="3" ry="6" fill="#a8703f" stroke="none"/>"##,
        ),
        (
            "stone",
            r##"<path fill="#aab6c1" stroke="none" d="M3 19L5 10L11 5L18 7L22 15L20 20H6Z"/><path fill="#d5dde4" stroke="none" d="M11 5L18 7L14 12L5 10Z"/>"##,
        ),
        (
            "oil",
            r##"<path fill="#8b7bd8" stroke="none" d="M12 2Q20 12 19 16A7 7 0 0 1 5 16Q4 12 12 2Z"/><path stroke="#d9d2ff" d="M9 16A3.5 3.5 0 0 0 12 19"/>"##,
        ),
        (
            "iron",
            r##"<path fill="#8fa3b8" stroke="none" d="M6 8H18L22 19H2Z"/><path fill="#c9d6e2" stroke="none" d="M7 5H17L18 8H6Z"/>"##,
        ),
        (
            "bullion",
            r##"<path fill="#f0b93c" stroke="none" d="M8 4H16L18 11H6ZM3 13H10L12 20H1ZM14 13H21L23 20H12Z"/>"##,
        ),
        (
            "chip",
            r##"<path stroke="#5fd6b8" d="M8 2V22M12 2V22M16 2V22M2 8H22M2 12H22M2 16H22"/><rect x="5" y="5" width="14" height="14" rx="2" fill="#1c7a66" stroke="#5fd6b8"/>"##,
        ),
        (
            "silicon",
            r##"<path fill="#7cc7f5" stroke="none" d="M12 1L20 9L12 23L4 9Z"/><path fill="#cfeeff" stroke="none" d="M12 1L15 9L12 23L4 9Z"/>"##,
        ),
        (
            "token",
            r##"<circle cx="12" cy="12" r="10" fill="#7a5cf0" stroke="#cabfff"/><path fill="#fff" stroke="none" d="M12 6L14 10L18 12L14 14L12 18L10 14L6 12L10 10Z"/>"##,
        ),
        // The tokens of the account, as the website draws them.
        (
            "gem",
            r##"<path fill="#ffc44d" stroke="#fff0bd" stroke-width="1.4" d="M12 1.6L21 6.8V17.2L12 22.4L3 17.2V6.8Z"/><path stroke="#7a4b06" stroke-width="2.2" d="M8 9L12 16L16 9"/>"##,
        ),
        (
            "store",
            r#"<path d="M4.5 8H19.5L20.5 21.5H3.5ZM8.5 11V6.5A3.5 3.5 0 0 1 15.5 6.5V11"/>"#,
        ),
        (
            "user",
            r#"<circle cx="12" cy="8" r="4.4"/><path d="M3.5 21C4 16.5 7.5 14.5 12 14.5S20 16.5 20.5 21"/>"#,
        ),
        (
            "out",
            r#"<path d="M10 4H4V20H10M9 12H21M16 7L21 12L16 17"/>"#,
        ),
        (
            "stop",
            r#"<rect x="5" y="5" width="14" height="14" rx="2.5" fill="currentColor"/>"#,
        ),
        (
            "more",
            r#"<path stroke-width="3.4" d="M5 12H5.1M12 12H12.1M19 12H19.1"/>"#,
        ),
        (
            "eye",
            r#"<path d="M1 12Q12 0 23 12Q12 24 1 12Z"/><circle cx="12" cy="12" r="3.4" fill="currentColor"/>"#,
        ),
        ("chev", r#"<path d="M6 9L12 15L18 9"/>"#),
        ("right", r#"<path d="M9 6L15 12L9 18"/>"#),
        ("left", r#"<path d="M15 6L9 12L15 18"/>"#),
        (
            "market",
            r#"<path d="M4 3H20L22 9H2ZM2 9A3.3 3.3 0 0 0 8.7 9A3.3 3.3 0 0 0 15.3 9A3.3 3.3 0 0 0 22 9M4 12.5V21H20V12.5M9 21V15.5H15V21"/>"#,
        ),
        (
            "swap",
            r#"<path d="M3 8H20M15 3L20 8L15 13M21 16H4M9 11L4 16L9 21"/>"#,
        ),
        (
            "repeat",
            r#"<path d="M4 11V10A4 4 0 0 1 8 6H20M16 2L20 6L16 10M20 13V14A4 4 0 0 1 16 18H4M8 14L4 18L8 22"/>"#,
        ),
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
            "hammer",
            r#"<path fill="currentColor" stroke="none" d="M12.5 3.2L17 1.5L22.5 7L20.6 8.9L19.2 8.6L16.6 11.2L10.8 5.4Z"/><path stroke-width="3.6" d="M12.8 9.2L3.6 18.4"/>"#,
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
            "dove",
            r#"<path fill="currentColor" stroke="none" d="M22.6 6.2L18.9 7.3C18 5.6 15.7 5.4 14.5 6.9L13 8.8C11.1 5.9 7.6 3.3 3 2.8C3 7.7 4.8 11.6 8 13.8L1.6 18.2C7.8 20.9 15.2 19.2 17.9 12.9L19.3 9.3Z"/>"#,
        ),
        (
            "branch",
            r#"<path d="M3 22L21 2"/><path fill="currentColor" d="M7 17Q0 14 4 8Q8 9 7 17M11 13Q6 8 11 3Q14 7 11 13M8 17Q15 15 17 19Q12 23 8 17M13 12Q19 9 22 13Q18 17 13 12M16 8Q16 2 22 2Q22 8 16 8Z"/>"#,
        ),
        (
            "layers",
            r#"<path d="M2 7L12 2L22 7L12 12ZM2 12L12 17L22 12M2 17L12 22L22 17"/>"#,
        ),
        (
            "cloud",
            r#"<path d="M7 18H17.5A4 4 0 0 0 17 10A6 6 0 0 0 5.6 11.5A3.3 3.3 0 0 0 7 18Z"/><path d="M4 21H11M14 21H20"/>"#,
        ),
        (
            "sun",
            r#"<circle cx="12" cy="12" r="4.6" fill="currentColor"/><path d="M12 1.5V4M12 20V22.5M1.5 12H4M20 12H22.5M4.6 4.6L6.3 6.3M17.7 17.7L19.4 19.4M4.6 19.4L6.3 17.7M17.7 6.3L19.4 4.6"/>"#,
        ),
        (
            "rain",
            r#"<path d="M7 14H17.5A4 4 0 0 0 17 6A6 6 0 0 0 5.6 7.5A3.3 3.3 0 0 0 7 14Z"/><path d="M8 17L6.5 21M13 17L11.5 21M18 17L16.5 21"/>"#,
        ),
        (
            "storm",
            r#"<path d="M8 13H7A3.3 3.3 0 0 1 5.6 6.8A6 6 0 0 1 17 5.5A4 4 0 0 1 17.5 13"/><path fill="currentColor" d="M13.5 9L8.5 16H12L10.5 22.5L16.5 14H12.8Z"/>"#,
        ),
        (
            "fog",
            r#"<path d="M7 11H17.5A3.6 3.6 0 0 0 17 4A6 6 0 0 0 5.6 5.3A3 3 0 0 0 7 11Z"/><path d="M3 15H16M19 15H21M3 19H7M10 19H21"/>"#,
        ),
        (
            "snow",
            r#"<path d="M12 2V22M3.3 7L20.7 17M20.7 7L3.3 17"/><path d="M9.5 3.8L12 6.2L14.5 3.8M9.5 20.2L12 17.8L14.5 20.2M3.6 10.2L6.9 9.1L6.2 5.6M20.4 13.8L17.1 14.9L17.8 18.4M20.4 10.2L17.1 9.1L17.8 5.6M3.6 13.8L6.9 14.9L6.2 18.4"/>"#,
        ),
        (
            "anchor",
            r#"<circle cx="12" cy="4.4" r="2.6"/><path stroke-width="2.2" d="M12 7V21.5M7.5 10.5H16.5M3 13.5C3.6 18.5 7 21.5 12 21.5S20.4 18.5 21 13.5M1 16L3 13L6 15M23 16L21 13L18 15"/>"#,
        ),
        (
            "check",
            r#"<path stroke-width="3.2" d="M4 13L10 19L20 6"/>"#,
        ),
        (
            "lock",
            r#"<path d="M7 11V8A5 5 0 0 1 17 8V11"/><rect x="4" y="11" width="16" height="11" rx="2.5" fill="currentColor"/>"#,
        ),
        (
            "unlock",
            r#"<path d="M7 11V7A5 5 0 0 1 16.6 5"/><rect x="4" y="11" width="16" height="11" rx="2.5" fill="currentColor"/>"#,
        ),
        (
            "deal",
            r#"<path d="M1 9L5 5L9 7L12 5L15 7L19 5L23 9M5 5L1 13L7 19L9 18M19 5L23 13L16 20L13 19M9 7L5 11L8 13L12 10L17 15M10 16L12 18M12 14L15 17"/>"#,
        ),
        (
            "podium",
            r#"<path d="M2 21H22M9 21V10H15V21M3 21V14H9M15 21V12H21V21"/><path fill="currentColor" d="M12 2L13.2 4.6L16 4.9L13.9 6.8L14.5 9.5L12 8.1L9.5 9.5L10.1 6.8L8 4.9L10.8 4.6Z"/>"#,
        ),
        (
            "bell",
            r#"<path d="M5 17V11A7 7 0 0 1 19 11V17L21 19H3Z"/><path d="M10 22H14"/>"#,
        ),
        (
            "scales",
            r#"<path d="M12 3V21M6 21H18M4 6H20M4 6L1 13A3 3 0 0 0 7 13ZM20 6L17 13A3 3 0 0 0 23 13Z"/>"#,
        ),
    ];
    for (k, path) in icons {
        write!(s,r#"<symbol id="i-{k}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round">{path}</symbol>"#).unwrap()
    }
    s += "</defs></svg>";
    s
}
