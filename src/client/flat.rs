//! The flat signs of the 2D map: one for every model of `models.rs`, under the same id, so the map
//! and the panels find a sign wherever they would show a model. Nothing here is rendered. A sign
//! is a few shapes that the browser draws at any size.
use std::fmt::Write;

/// Troops are pieces of a board game: a plate in the color of their region, `--hue`, and what
/// they are in dark ink.
const TROOPS: [(&str, &str); 6] = [
    (
        "soldier",
        r#"<path d="M-26 -8V-19Q-26 -30 -14 -30H8Q20 -30 20 -19V-8Z"/><circle cx="-3" cy="-41" r="10"/><path d="M-19 -43Q-18 -59 -3 -59T13 -43Z"/><path fill="none" stroke-width="5" d="M29 -9V-58M29 -26L23 -14"/>"#,
    ),
    (
        "rival",
        r#"<path d="M-23 -8V-19Q-23 -30 -11 -30H11Q23 -30 23 -19V-8Z"/><circle cy="-41" r="10"/><path d="M-16 -43Q-15 -57 0 -57T16 -43ZM-2.5 -63H2.5V-55H-2.5Z"/><path fill="none" stroke-width="4.5" d="M31 -9V-56M-31 -9V-56"/>"#,
    ),
    (
        "cavalry",
        r#"<path d="M-36 -25H34L38 -16Q36 -8 28 -8H-30Q-38 -8 -39 -16ZM-20 -28L-15 -43H10L18 -28Z"/><path fill="none" stroke-width="6" d="M12 -37H40"/><g fill="var(--hue,#9cc3dd)"><circle cx="-25" cy="-15.5" r="4"/><circle cx="-9" cy="-15.5" r="4"/><circle cx="8" cy="-15.5" r="4"/><circle cx="24" cy="-15.5" r="4"/></g>"#,
    ),
    (
        "cannon",
        r#"<path fill="none" stroke-width="10" d="M-12 -27L32 -53"/><path fill="none" stroke-width="6" d="M-8 -20L-37 -9"/><path fill="none" stroke-width="5" d="M10 -52L18 -30"/><circle cy="-21" r="14"/><circle cy="-21" r="7" fill="var(--hue,#9cc3dd)"/><circle cy="-21" r="3"/>"#,
    ),
    (
        "ranger",
        r#"<path d="M-26 -8V-19Q-26 -30 -14 -30H8Q20 -30 20 -19V-8Z"/><circle cx="-3" cy="-40" r="10"/><path d="M-27 -44Q-15 -46 -15 -51Q-14 -62 -3 -58Q8 -62 9 -51Q9 -46 21 -44Q-3 -37 -27 -44Z"/><path fill="none" stroke-width="5" d="M29 -9V-58M29 -26L23 -14"/>"#,
    ),
    (
        "amphibian",
        r#"<path d="M-39 -39H39L28 -21H-28ZM-14 -42L-9 -55H12L19 -42Z"/><path fill="none" stroke-width="5" d="M14 -50H35"/><path fill="none" stroke-width="5" d="M-37 -10q6 -7 12.3 0t12.3 0t12.3 0t12.3 0t12.3 0t12.3 0"/>"#,
    ),
];

/// People at work: what they wear on their head, the color of their shirt and their tool.
const PEOPLE: [(&str, &str, &str, &str); 6] = [
    (
        "worker",
        r##"<path fill="#ffb23e" d="M-25 -51H25Q22 -76 0 -76T-25 -51Z"/>"##,
        "#e8703a",
        r##"<path stroke="#0d2233" stroke-width="11" d="M41 -4V-46"/><path stroke="#c98d55" stroke-width="5" d="M41 -4V-46"/><path fill="#aebcc8" d="M28 -60H54V-46H28Z"/>"##,
    ),
    (
        "farmer",
        r##"<ellipse cy="-54" rx="33" ry="7" fill="#f0cd6b"/><path fill="#f0cd6b" d="M-16 -56Q-14 -77 0 -77T16 -56Z"/>"##,
        "#5aa653",
        r##"<path stroke="#0d2233" stroke-width="10" d="M41 -4V-60M31 -70V-58Q31 -48 41 -48T51 -58V-70"/><path stroke="#d9a05f" stroke-width="4.5" d="M41 -4V-60M31 -70V-58Q31 -48 41 -48T51 -58V-70"/>"##,
    ),
    (
        "logger",
        r##"<path fill="#3f7f58" d="M-19 -51Q-20 -76 0 -76T19 -51Z"/>"##,
        "#c9483c",
        r##"<path stroke="#0d2233" stroke-width="11" d="M38 -4V-64"/><path stroke="#c98d55" stroke-width="5" d="M38 -4V-64"/><path fill="#cfd9e2" d="M38 -66Q50 -72 58 -66V-44Q50 -48 38 -48Z"/>"##,
    ),
    (
        "mason",
        r##"<path fill="#dfe6ec" d="M-25 -51H25Q22 -76 0 -76T-25 -51Z"/>"##,
        "#6d8297",
        r##"<path stroke="#0d2233" stroke-width="11" d="M41 -4V-62"/><path stroke="#c98d55" stroke-width="5" d="M41 -4V-62"/><path stroke="#0d2233" stroke-width="12" d="M23 -52Q41 -72 59 -52"/><path stroke="#aebcc8" stroke-width="5.5" d="M23 -52Q41 -72 59 -52"/>"##,
    ),
    (
        "spy",
        r##"<path fill="#2c323c" d="M-34 -52Q0 -62 34 -52Q0 -45 -34 -52ZM-19 -56L-14 -78Q0 -71 14 -78L19 -56Z"/><path stroke="#b8433a" stroke-width="5" d="M-16 -61Q0 -66 16 -61"/><path fill="#15181d" stroke="none" d="M-13 -48H13V-41H3L0 -44L-3 -41H-13Z"/>"##,
        "#b89a6a",
        r##"<path fill="#6b4427" d="M33 -24H59V-4H33Z"/><path stroke-width="3" d="M41 -24V-31H51V-24"/>"##,
    ),
    (
        "guard",
        r##"<path fill="#4a6fa5" d="M-26 -68Q0 -86 26 -68L17 -57H-17Z"/><path fill="#1b2433" d="M-19 -57H19Q16 -50 0 -50T-19 -57Z"/><circle cy="-66" r="4.5" fill="#ffc457" stroke-width="2.5"/>"##,
        "#4a6fa5",
        r##"<path fill="none" stroke="#0d2233" stroke-width="11" d="M38 -10L42 -28"/><path stroke="#8a5a35" stroke-width="5" d="M38 -10L42 -28"/><circle cx="45" cy="-42" r="13" fill="#bfe6f7"/>"##,
    ),
];

/// Everything else that stands on the map or on a card.
const THINGS: [(&str, &str); 28] = [
    (
        "envoy",
        r##"<path fill="#f6f1e4" d="M-50 -9V-26Q-49 -34 -39 -35L-25 -54H14L30 -35Q50 -34 50 -22V-9Z"/><path fill="#6fb2d3" d="M-29 -36L-19 -48H-6V-36ZM0 -36V-48H11L21 -36Z"/><circle cx="-27" cy="-9" r="10" fill="#39485a"/><circle cx="28" cy="-9" r="10" fill="#39485a"/><path fill="none" d="M-44 -34V-66"/><path fill="var(--hue,#f0b93c)" d="M-44 -67H-20L-26 -58L-20 -49H-44Z"/>"##,
    ),
    (
        "ship",
        r##"<path fill="#e6eef4" d="M-46 -26V-52H-20V-26Z"/><path fill="#f0b93c" d="M-14 -26V-42H6V-26Z"/><path fill="#4aa68b" d="M8 -26V-42H28V-26Z"/><path fill="#d9573c" d="M-41 -52V-66H-29V-52Z"/><path fill="#b8433a" d="M-56 -26H56L43 -2H-46Z"/><path stroke="#fff" stroke-width="4" d="M-45 -16H42"/>"##,
    ),
    (
        "siegeship",
        r##"<path fill="none" stroke-width="9" d="M-6 -50V-72M-14 -65H2"/><path stroke="#cfd9e2" stroke-width="3" d="M-6 -48V-72M-14 -65H2"/><path fill="#9db0c0" d="M-22 -24V-50H8V-24Z"/><path stroke-width="12" d="M22 -35L52 -47"/><path stroke="#9db0c0" stroke-width="5" d="M22 -35L52 -47"/><path fill="#71879a" d="M12 -24Q13 -40 24 -40T36 -24ZM-46 -24Q-45 -38 -36 -38T-27 -24Z"/><path fill="#51667a" d="M-58 -24H60L46 -2H-48Z"/><path stroke="#e2574c" stroke-width="4" d="M-46 -12H46"/>"##,
    ),
    (
        "yacht",
        r##"<path fill="#fff" d="M-3 -20V-84L-40 -20Z"/><path fill="#ff8b6b" d="M5 -20V-74Q32 -52 36 -20Z"/><path fill="#f4f8fb" d="M-46 -14H48Q42 0 28 0H-28Q-42 0 -46 -14Z"/>"##,
    ),
    (
        "cruiser",
        r##"<path fill="#6fb2d3" d="M-26 -22L-14 -42H14L30 -22Z"/><path fill="#fff" d="M-52 -22H56Q48 0 30 0H-42Z"/><path stroke="#3a8fc0" stroke-width="4" d="M-42 -11H40"/>"##,
    ),
    (
        "balloons",
        r##"<path fill="none" stroke-width="3" d="M-20 -46Q-14 -20 0 0Q14 -24 21 -48M0 -60V0"/><ellipse cx="-22" cy="-58" rx="15" ry="18" fill="#ff5d7a"/><ellipse cx="22" cy="-60" rx="15" ry="18" fill="#3fa9ff"/><ellipse cy="-74" rx="15" ry="18" fill="#ffc83d"/>"##,
    ),
    (
        "hotair",
        r##"<path fill="none" stroke-width="3" d="M-14 -34L-8 -14M14 -34L8 -14"/><path fill="#ff7a4d" d="M-13 -32Q-36 -46 -36 -64Q-34 -94 0 -94T36 -64Q36 -46 13 -32Z"/><path fill="#ffe08a" stroke="none" d="M-6 -34Q-17 -64 -5 -92H5Q17 -64 6 -34Z"/><path fill="#b07a45" d="M-10 -15H10V0H-10Z"/>"##,
    ),
    (
        "rome",
        r##"<path fill="#8fb3c7" d="M-20 -52Q-20 -78 0 -78T20 -52Z"/><path fill="none" d="M0 -78V-90"/><path fill="#ecd3a2" d="M-50 0V-46Q-30 -56 0 -56T50 -46V0Z"/><path fill="none" stroke-width="3" d="M-50 -24Q0 -32 50 -24"/><path stroke="none" fill="#7b4f34" d="M-42 0V-11Q-37 -19 -32 -11V0ZM-23 0V-13Q-18 -21 -13 -13V0ZM-5 0V-14Q0 -22 5 -14V0ZM13 0V-13Q18 -21 23 -13V0ZM32 0V-11Q37 -19 42 -11V0ZM-40 -30V-38Q-35 -45 -30 -38V-31ZM-19 -33V-41Q-14 -48 -9 -41V-34ZM9 -34V-41Q14 -48 19 -41V-33ZM30 -31V-38Q35 -45 40 -38V-30Z"/>"##,
    ),
    (
        "town",
        r##"<path fill="#f7ecd6" d="M-8 0V-58H12V0Z"/><path fill="#c2573a" d="M-13 -58L2 -80L17 -58Z"/><path fill="#f2cf9a" d="M-48 0V-32H-12V0Z"/><path fill="#d0683f" d="M-54 -32L-30 -52L-6 -32Z"/><path fill="#f6e3bf" d="M14 0V-26H48V0Z"/><path fill="#db7d4c" d="M8 -26L31 -45L54 -26Z"/><path stroke="none" fill="#33566e" d="M-36 0V-16H-24V0ZM26 0V-14H36V0ZM-2 -50H6V-40H-2ZM-2 -32H6V-22H-2Z"/>"##,
    ),
    (
        "suburb",
        r##"<path fill="#f2cf9a" d="M-42 0V-32H0V0Z"/><path fill="#d0683f" d="M-48 -32L-21 -54L6 -32Z"/><path fill="#f6e3bf" d="M6 0V-24H40V0Z"/><path fill="#c2573a" d="M0 -24L23 -42L46 -24Z"/><path stroke="none" fill="#33566e" d="M-28 0V-17H-15V0ZM18 0V-13H28V0Z"/>"##,
    ),
    (
        "hall",
        r##"<path fill="none" d="M0 -62V-88"/><path fill="#e2574c" d="M0 -88H22L17 -80L22 -72H0Z"/><path fill="#d0683f" d="M-48 -42L0 -64L48 -42Z"/><path fill="#f7ecd6" d="M-42 -8V-42H42V-8Z"/><path fill="#d5dde4" d="M-50 0V-9H50V0Z"/><path stroke="none" fill="#33566e" d="M-32 -10V-34H-24V-10ZM-14 -10V-34H-6V-10ZM6 -10V-34H14V-10ZM24 -10V-34H32V-10Z"/>"##,
    ),
    (
        "warehouse",
        r##"<path fill="#e39b63" d="M-48 0V-42H48V0Z"/><path fill="#4f9d94" d="M-55 -40L0 -68L55 -40Z"/><path fill="#2f6d6a" d="M-24 0V-31H24V0Z"/><path fill="none" stroke-width="3" d="M-24 -21H24M-24 -11H24"/><path fill="#d9a867" d="M27 0V-20H49V0ZM-49 0V-18H-29V0Z"/>"##,
    ),
    (
        "bank",
        r##"<path fill="#f2cf9a" d="M-44 0V-34H44V0Z"/><path fill="#fff" d="M-52 -34L-44 -62H44L52 -34Z"/><path stroke="none" fill="#e2574c" d="M-50 -36L-43 -60H-28L-31 -36ZM-12 -36L-11 -60H5L7 -36ZM26 -36L22 -60H42L49 -36Z"/><path fill="#8a5a35" d="M-50 0V-16H50V0Z"/><g stroke-width="3"><circle cx="-32" cy="-20" r="7" fill="#ffb23e"/><circle cx="-18" cy="-20" r="7" fill="#ffb23e"/><circle cx="4" cy="-20" r="7" fill="#6cb85a"/><circle cx="18" cy="-20" r="7" fill="#6cb85a"/><circle cx="36" cy="-20" r="7" fill="#d9573c"/></g>"##,
    ),
    (
        "barracks",
        r##"<path fill="none" d="M-38 -38V-82"/><path fill="#e2574c" d="M-38 -82H-12L-18 -73L-12 -64H-38Z"/><path fill="#b9c79a" d="M-52 0V-32H52V0Z"/><path fill="#5f7a4a" d="M-58 -30L-46 -52H46L58 -30Z"/><path stroke="none" fill="#2c4030" d="M-9 0V-21H9V0ZM-42 -11V-22H-30V-11ZM-25 -11V-22H-15V-11ZM15 -11V-22H25V-11ZM30 -11V-22H42V-11Z"/>"##,
    ),
    (
        "stable",
        r##"<path fill="#a9b7c4" d="M-54 0V-44Q0 -70 54 -44V0Z"/><path fill="#46586a" d="M-44 0V-34H-4V0ZM4 0V-34H44V0Z"/><path fill="none" stroke="#a9b7c4" stroke-width="3" d="M-41 -23H-7M-41 -12H-7M7 -23H41M7 -12H41"/><circle cy="-47" r="6" fill="#ffb23e"/>"##,
    ),
    (
        "foundry",
        r##"<path fill="#8d5a45" d="M26 -30V-78H42V-30Z"/><path fill="#c27a50" d="M-52 0V-36H52V0Z"/><path fill="#7b4632" d="M-56 -36L-42 -54H20V-36Z"/><path fill="#ffb23e" d="M-14 0V-14Q0 -30 14 -14V0Z"/><path stroke="none" fill="#3b2a24" d="M-42 -12V-26H-26V-12ZM26 -12V-26H42V-12Z"/>"##,
    ),
    (
        "tower",
        r##"<path fill="none" stroke-width="10" d="M-20 -2L-9 -52H9L20 -2M-17 -16L12 -36M17 -16L-12 -36"/><path fill="none" stroke="#aebcc8" stroke-width="4" d="M-20 -2L-9 -52H9L20 -2M-17 -16L12 -36M17 -16L-12 -36"/><path fill="#d5dde4" d="M-22 -62V-50H22V-62Z"/><path fill="#7fc0ff" d="M-26 -90Q-22 -62 8 -64Z"/><path fill="none" stroke-width="3.5" d="M-9 -77L6 -90"/><circle cx="8" cy="-91" r="4" fill="#e2574c"/>"##,
    ),
    (
        "castle",
        r##"<path fill="#97a6b3" d="M-54 0V-58H-44V-50H-36V-58H-26V-40H26V-58H36V-50H44V-58H54V0Z"/><path fill="#b9c5cf" d="M-26 0V-46H-17V-39H-5V-46H5V-39H17V-46H26V0Z"/><path stroke="none" fill="#26384a" d="M-10 0V-14Q0 -26 10 -14V0ZM-44 -24V-36H-37V-24ZM37 -24V-36H44V-24Z"/>"##,
    ),
    (
        "farm",
        r##"<path fill="#d9553d" d="M-46 0V-32L-38 -48L-20 -58L-2 -48L6 -32V0Z"/><path fill="#fff" d="M-30 0V-24H-10V0Z"/><path stroke-width="3" d="M-30 0L-10 -24M-30 -24L-10 0"/><g fill="#f2cf63" stroke-width="3"><path d="M20 0V-22M34 0V-28M48 0V-20" fill="none"/><ellipse cx="20" cy="-26" rx="5.5" ry="11"/><ellipse cx="34" cy="-33" rx="5.5" ry="11"/><ellipse cx="48" cy="-24" rx="5.5" ry="11"/></g>"##,
    ),
    (
        "forest",
        r##"<path fill="#8a5a35" d="M-26 0V-14H-16V0ZM14 0V-14H24V0Z"/><path fill="#3f8f5c" d="M-50 -12L-21 -74L8 -12Z"/><path fill="#57ab6d" d="M-8 -12L19 -58L46 -12Z"/><g fill="#e3b27c"><circle cx="34" cy="-7" r="7"/><circle cx="49" cy="-7" r="7"/><circle cx="41.5" cy="-19" r="7"/></g>"##,
    ),
    (
        "quarry",
        r##"<path fill="#aab6c1" d="M-54 0L-34 -42L-14 -30L8 -62L36 -34L54 0Z"/><path stroke="none" fill="#dfe6ec" d="M8 -58L-2 -42L12 -34L22 -44Z"/><path stroke="#0d2233" stroke-width="10" d="M-30 -6L6 -34"/><path stroke="#c98d55" stroke-width="4.5" d="M-30 -6L6 -34"/><path fill="none" stroke-width="8" d="M-6 -48Q14 -44 18 -22"/>"##,
    ),
    (
        "works",
        r##"<path fill="#98a7b5" d="M-46 -30V-76H-32V-30ZM-24 -30V-68H-10V-30Z"/><path fill="#c7d2db" d="M-54 0V-34L-24 -34V-34L2 -50V-34L28 -50V-34L54 -50V0Z"/><path stroke="none" fill="#33566e" d="M-44 -8V-22H-28V-8ZM-18 -8V-22H-2V-8ZM8 -8V-22H24V-8ZM34 -8V-22H46V-8Z"/><path stroke="none" fill="#e2574c" d="M-44 -74H-34V-67H-44ZM-22 -66H-12V-59H-22Z"/>"##,
    ),
    (
        "barricade",
        r##"<path fill="none" stroke-width="6" d="M-36 0V-46M36 0V-46"/><path fill="#fff" d="M-52 -42H52V-26H-52ZM-52 -20H52V-6H-52Z"/><path stroke="none" fill="#e2574c" d="M-50 -28L-40 -40H-22L-32 -28ZM-14 -28L-4 -40H14L4 -28ZM22 -28L32 -40H50V-28ZM-50 -8V-18H-40L-32 -8ZM-14 -8L-22 -18H-4L4 -8ZM22 -8L14 -18H32L40 -8Z"/>"##,
    ),
    (
        "trap",
        r##"<path fill="#8a5a35" d="M-52 0L-42 -14H42L52 0Z"/><path fill="#cfd9e2" d="M-42 -14L-33 -48L-24 -14ZM-18 -14L-9 -54L0 -14ZM6 -14L15 -48L24 -14ZM26 -14L34 -42L42 -14Z"/>"##,
    ),
    (
        "fountain",
        r##"<path fill="none" stroke="#0d2233" stroke-width="10" d="M0 -30V-62M0 -60Q-24 -72 -30 -34M0 -60Q24 -72 30 -34"/><path fill="none" stroke="#7fd0f5" stroke-width="4.5" d="M0 -30V-62M0 -60Q-24 -72 -30 -34M0 -60Q24 -72 30 -34"/><path fill="#d5dde4" d="M-8 -8V-34H8V-8Z"/><path fill="#5bb8e6" d="M-44 -22H44V-8H-44Z"/><path fill="#d5dde4" d="M-52 -16H52L42 0H-42Z"/>"##,
    ),
    (
        "pond",
        r##"<ellipse cy="-14" rx="52" ry="17" fill="#5bb8e6"/><path fill="#ffb23e" d="M-22 -16Q-4 -32 14 -18L28 -26V-6L14 -14Q-4 0 -22 -16Z"/><circle cx="-10" cy="-18" r="1.5"/>"##,
    ),
    (
        "port",
        r##"<path fill="#5bb8e6" d="M-56 -8H56V4H-56Z"/><path fill="none" stroke-width="11" d="M-10 -20V-58H34M-10 -46L4 -58"/><path fill="none" stroke="#f0b93c" stroke-width="5" d="M-10 -20V-58H34M-10 -46L4 -58"/><path fill="none" stroke-width="3" d="M30 -54V-44"/><path fill="#4aa68b" d="M20 -44H40V-30H20Z"/><path fill="#c98d55" d="M-54 -20H12V-10H-54Z"/><path fill="none" stroke-width="5" d="M-44 -8V2M-6 -8V2"/><path fill="#d9573c" d="M16 -20H54L46 -4H22Z"/><path fill="#f6e3bf" d="M-52 -20V-42H-28V-20Z"/><path fill="#d0683f" d="M-56 -42L-40 -56L-24 -42Z"/>"##,
    ),
    (
        "ruins",
        r##"<path fill="#8e99a3" d="M-50 0V-44L-40 -36L-34 -52L-24 -30V0ZM24 0V-24L34 -40L42 -30L50 -36V0Z"/><path fill="#6f7a85" d="M-28 0L-16 -18L2 -12L14 -22L28 0Z"/><path fill="#5a4636" d="M-20 -22L18 -44L22 -37L-16 -15Z"/>"##,
    ),
];

/// The trucks of the trade, by their load, as on the rigs of `models.rs`. They head east.
const LOADS: [&str; 4] = [
    r##"<path fill="#f4f8fb" d="M-56 -10V-48H16V-10Z"/><path stroke="#5bb8e6" stroke-width="6" d="M-52 -24H12"/><path fill="#5bb8e6" stroke="none" d="M-20 -46L-13 -39L-20 -32L-27 -39Z"/>"##,
    r##"<path fill="#46586a" d="M-56 -10V-18H16V-10Z"/><path fill="none" d="M-52 -18V-46M12 -18V-46"/><path fill="#a8703f" d="M-48 -18V-31H10V-18ZM-42 -31V-43H4V-31Z"/>"##,
    r##"<path fill="#aab6c1" d="M-46 -38L-34 -52L-18 -46L-4 -54L8 -38Z"/><path fill="#d9953c" d="M-58 -40H16V-10H-48Z"/>"##,
    r##"<path fill="#2f5876" d="M-56 -10V-50H16V-10Z"/><circle cx="-20" cy="-30" r="11" fill="#ffcf60"/><path fill="none" stroke-width="3" d="M-20 -36V-24"/>"##,
];

/// Whether something that heads for `angle` on the screen goes to the left.
pub fn westward(angle: f32) -> bool {
    angle.cos() < -0.01
}

/// The ink around every sign. A copy takes nothing from what stands around its original, so each
/// sign carries it.
const INK: &str =
    r##"stroke="#0d2233" stroke-width="4" stroke-linecap="round" stroke-linejoin="round""##;

pub fn definitions() -> String {
    let mut out = String::new();
    for (key, body) in TROOPS {
        write!(out, r##"<g id="m{key}" {INK} fill="#0d2233"><rect x="-48" y="-72" width="96" height="74" rx="17" stroke-width="3" fill="#f3f7fa"/><rect x="-42" y="-66" width="84" height="62" rx="11" stroke="none" fill="var(--hue,#9cc3dd)"/><g stroke-width="1.5">{body}</g></g>"##).unwrap()
    }
    for (key, hat, shirt, tool) in PEOPLE {
        write!(out, r##"<g id="m{key}" {INK} fill="none">{tool}<path fill="{shirt}" d="M-32 0V-16Q-32 -30 -17 -30H17Q32 -30 32 -16V0Z"/><circle cy="-46" r="17" fill="#f0c39a"/>{hat}</g>"##).unwrap()
    }
    for (key, body) in THINGS {
        write!(out, r##"<g id="m{key}" {INK}>{body}</g>"##).unwrap()
    }
    // One picture for each side they can drive to.
    for (kind, load) in LOADS.iter().enumerate() {
        write!(out, r##"<g id="rig{kind}" {INK}>{load}<path fill="#d9573c" d="M18 -10V-42H36L50 -26V-10Z"/><path fill="#a9dcf2" d="M25 -26V-36H34L42 -26Z"/><g fill="#39485a"><circle cx="-40" cy="-8" r="9"/><circle cx="-18" cy="-8" r="9"/><circle cx="33" cy="-8" r="9"/></g></g>"##).unwrap()
    }
    for heading in 0..12 {
        let turn = if westward(std::f32::consts::TAU * heading as f32 / 12.) {
            r#" transform="scale(-1 1)""#
        } else {
            ""
        };
        for kind in 0..5 {
            let model = if kind == 4 {
                "mship".into()
            } else {
                format!("rig{kind}")
            };
            write!(
                out,
                r##"<g id="rig{kind}-{heading}"{turn}><use href="#{model}"/></g>"##
            )
            .unwrap()
        }
    }
    out
}
