//! The app's own icons, drawn on a grid of 20 with round 1.6 lines.

use rune::Icon;

macro_rules! icons {
    ($($name:ident = $id:literal, $paths:literal;)*) => {
        $(pub static $name: Icon = Icon { name: $id, view: 20.0, body: concat!(
            r#"<g fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round">"#,
            $paths, "</g>") };)*
    };
}

icons! {
    PLUS = "kd-plus", r#"<path d="M10 4v12M4 10h12"/>"#;
    MINUS = "kd-minus", r#"<path d="M4 10h12"/>"#;
    UNDO = "kd-undo", r#"<path d="M7 4 3.5 7.5 7 11"/><path d="M3.5 7.5h8a4.5 4.5 0 0 1 0 9H8"/>"#;
    REDO = "kd-redo", r#"<path d="M13 4l3.5 3.5L13 11"/><path d="M16.5 7.5h-8a4.5 4.5 0 0 0 0 9H12"/>"#;
    MORE = "kd-more", r#"<path d="M4.5 10h.01M10 10h.01M15.5 10h.01" stroke-width="2.6"/>"#;
    ALL = "kd-all", r#"<path d="M3.5 7V3.5H7M13 3.5h3.5V7M16.5 13v3.5H13M7 16.5H3.5V13"/>"#;
    CARD = "kd-card", r#"<rect x="3" y="5" width="14" height="10" rx="2.5"/><path d="M6 8.5h6M6 11.5h3"/>"#;
    NOTE = "kd-note", r#"<path d="M5.5 3h9A1.5 1.5 0 0 1 16 4.5v7.5l-5 5H5.5A1.5 1.5 0 0 1 4 15.500v-11A1.500 1.500 0 0 1 5.500 3z"/><path d="M11 17v-3.500a1.500 1.500 0 0 1 1.500-1.500H16M7 7h6M7 10h3"/>"#;
    LIST = "kd-list", r#"<path d="M3 5.500l1.300 1.300L6.500 4.500M3 13.500l1.300 1.300 2.200-2.300M10 6h7M10 14h7"/>"#;
    PENCIL = "kd-pencil", r#"<path d="M4 16l.8-3.400L13.300 4.100a1.500 1.500 0 0 1 2.100 0l.5.5a1.500 1.500 0 0 1 0 2.100L7.400 15.200z"/>"#;
    COPY = "kd-copy", r#"<rect x="7" y="7" width="9.500" height="9.500" rx="2"/><path d="M13 4.500A1.500 1.500 0 0 0 11.500 3.500h-6a2 2 0 0 0-2 2v6A1.500 1.500 0 0 0 4.500 13"/>"#;
    BIN = "kd-bin", r#"<path d="M3.500 5.500h13M8 5.500V4a1 1 0 0 1 1-1h2a1 1 0 0 1 1 1v1.500M5 5.500l.7 10a1.500 1.500 0 0 0 1.500 1.500h5.600a1.500 1.500 0 0 0 1.500-1.500l.7-10"/>"#;
    DOWN = "kd-down", r#"<path d="M10 3v9M6.500 8.500 10 12l3.500-3.500M3.500 16.500h13"/>"#;
    UP = "kd-up", r#"<path d="M10 12V3M6.500 6.500 10 3l3.500 3.500M3.500 16.500h13"/>"#;
    CLOSE = "kd-close", r#"<path d="M5.500 5.500l9 9M14.500 5.500l-9 9"/>"#;
    CHECK = "kd-check", r#"<path d="M4.500 10.500l3.700 3.700 7.300-8"/>"#;
    CORNER = "kd-corner", r#"<path d="M15 8l-7 7M15 13l-2 2"/>"#;
}
