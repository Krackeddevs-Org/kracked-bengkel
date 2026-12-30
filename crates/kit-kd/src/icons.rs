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
    PANEL = "kd-panel", r#"<rect x="3" y="4" width="14" height="12" rx="2.5"/><path d="M8 4v12"/>"#;
    BOARD = "kd-board", r#"<rect x="3" y="3.500" width="6" height="8" rx="1.500"/><rect x="11.500" y="3.500" width="5.500" height="5" rx="1.500"/><rect x="11.500" y="11.500" width="5.500" height="5" rx="1.500"/><path d="M3.500 15.500h5"/>"#;
    PAGE = "kd-page", r#"<path d="M5.500 3h6L15.500 7v8.500a1.500 1.500 0 0 1-1.500 1.500H5.500A1.500 1.500 0 0 1 4 15.500v-11A1.500 1.500 0 0 1 5.500 3z"/><path d="M11.500 3v4h4M7 10.500h5.500M7 13.500h3.500"/>"#;
    TABLE = "kd-table", r#"<rect x="3" y="4" width="14" height="12" rx="2"/><path d="M3 8h14M3 12h14M8.500 8v8"/>"#;
    GRAPH = "kd-graph", r#"<circle cx="5" cy="6" r="2"/><circle cx="15" cy="5" r="2"/><circle cx="11" cy="15" r="2"/><path d="M7 5.800l6-.6M6 7.800l4 5.400M14.300 6.900l-2.600 6.200"/>"#;
    CALENDAR = "kd-calendar", r#"<rect x="3" y="4.500" width="14" height="12" rx="2"/><path d="M3 8.500h14M7 3v3M13 3v3"/>"#;
    COLUMNS = "kd-columns", r#"<rect x="3" y="4" width="3.800" height="12" rx="1.200"/><rect x="8.100" y="4" width="3.800" height="8" rx="1.200"/><rect x="13.200" y="4" width="3.800" height="10" rx="1.200"/>"#;
    ROWS = "kd-rows", r#"<path d="M3.500 5.500h13M3.500 10h13M3.500 14.500h13"/>"#;
    RIGHT = "kd-right", r#"<path d="M8 5l5 5-5 5"/>"#;
    LEFT = "kd-left", r#"<path d="M12 5l-5 5 5 5"/>"#;
    OPENED = "kd-opened", r#"<path d="M5 8l5 5 5-5"/>"#;
    SEARCH = "kd-search", r#"<circle cx="9" cy="9" r="5"/><path d="M13 13l3.500 3.500"/>"#;
    SLIDERS = "kd-sliders", r#"<path d="M3.500 6h6M13.500 6h3M3.500 14h3M10.500 14h6"/><circle cx="11.500" cy="6" r="2"/><circle cx="8.500" cy="14" r="2"/>"#;
    OUT = "kd-out", r#"<path d="M11.500 4H16v4.500M16 4l-7 7M14 11.500V15a1.500 1.500 0 0 1-1.500 1.500H5.500A1.500 1.500 0 0 1 4 15V8a1.500 1.500 0 0 1 1.500-1.500H9"/>"#;
    HEADING = "kd-heading", r#"<path d="M5 4.500v11M15 4.500v11M5 10h10"/>"#;
    BOLD = "kd-bold", r#"<path d="M6.500 4.500v11h4.700a3 3 0 0 0 0-6H6.500h4a2.500 2.500 0 0 0 0-5z" stroke-width="2"/>"#;
    ITALIC = "kd-italic", r#"<path d="M9 4.500h5M6 15.500h5M11.500 4.500l-3 11"/>"#;
    BULLETS = "kd-bullets", r#"<path d="M8 6h8.500M8 14h8.500"/><path d="M4 6h.01M4 14h.01" stroke-width="2.800"/>"#;
    TASK = "kd-task", r#"<rect x="3.500" y="3.500" width="13" height="13" rx="3"/><path d="M7 10.200l2.200 2.200 4-4.600"/>"#;
    LINK = "kd-link", r#"<path d="M8.500 11.500l3-3M9.500 6.500l1.800-1.800a2.800 2.800 0 0 1 4 4L13.500 10.500M10.500 13.500l-1.800 1.800a2.800 2.800 0 0 1-4-4L6.500 9.500"/>"#;
    TIMER = "kd-timer", r#"<circle cx="10" cy="11.500" r="5.500"/><path d="M10 8.500v3l2 1.200M8 3h4M10 3v3"/>"#;
    FLAG = "kd-flag", r#"<path d="M5 17V3.500M5 4.500c2.500-1.500 4.500 1.500 7 .5 1.200-.4 2-.8 3-.8v7c-1 0-1.800.4-3 .8-2.500 1-4.500-2-7-.5"/>"#;
    GOAL = "kd-goal", r#"<circle cx="10" cy="10" r="6.500"/><circle cx="10" cy="10" r="2.500"/>"#;
    HABITS = "kd-habits", r#"<path d="M3.500 6.500 5 8l2.500-3M3.500 13.500 5 15l2.500-3"/><circle cx="13.500" cy="6.500" r="2.500"/><circle cx="13.500" cy="13.500" r="2.500"/>"#;
    PACKS = "kd-packs", r#"<path d="M10 3l6.500 3.500v7L10 17l-6.500-3.500v-7z"/><path d="M3.500 6.500 10 10l6.500-3.500M10 10v7"/>"#;
    PLAY = "kd-play", r#"<path d="M7 4.500v11l8.500-5.500z"/>"#;
    PAUSE = "kd-pause", r#"<path d="M7 5v10M13 5v10" stroke-width="2.400"/>"#;
    OWN = "kd-own", r#"<path d="M4 16c0-2.500 1.500-3.500 3-3.500a2 2 0 0 1 2 2c0 1.500-1.500 2-5 1.500z"/><path d="M8.500 12.700 14.800 4.400a1.200 1.200 0 0 1 1.900 1.400L10.300 14"/>"#;
    GRID = "kd-grid", r#"<path d="M3.500 7.500h13M3.500 12.500h13M7.500 3.500v13M12.500 3.500v13"/>"#;
    DOTS = "kd-dots", r#"<path d="M5 5h.01M10 5h.01M15 5h.01M5 10h.01M10 10h.01M15 10h.01M5 15h.01M10 15h.01M15 15h.01" stroke-width="2.200"/>"#;
    PLAIN = "kd-plain", r#"<rect x="3.500" y="3.500" width="13" height="13" rx="3"/>"#;
    TAG = "kd-tag", r#"<path d="M10.500 3.500h6v6L9.300 16.700a1.500 1.500 0 0 1-2.100 0l-3.900-3.900a1.500 1.500 0 0 1 0-2.100z"/><path d="M13.300 6.700h.01" stroke-width="2.400"/>"#;
    AGAIN = "kd-again", r#"<path d="M4 4v4h4"/><path d="M4.500 8A6 6 0 1 1 4 11.500"/>"#;
    SELECT = "kd-select", r#"<path d="M4.500 3.500l11.500 5-5 1.900-2 5.100z"/>"#;
    HAND = "kd-hand", r#"<path d="M6.500 10V5.200a1.200 1.200 0 0 1 2.400 0V9M8.900 9V4a1.200 1.200 0 0 1 2.400 0v5M11.300 9V5a1.200 1.200 0 0 1 2.400 0v5M13.700 10V7.500a1.200 1.200 0 0 1 2.300 0V12c0 3-1.800 5-4.700 5-2.300 0-3.300-1-4.400-2.800L4.300 11a1.200 1.200 0 0 1 2-1.300z"/>"#;
    WORDS = "kd-words", r#"<path d="M4.500 6V4.500h11V6M10 4.500v11M7.800 15.500h4.400"/>"#;
    SHAPES = "kd-shapes", r#"<rect x="3" y="8.500" width="8.500" height="8.500" rx="1.500"/><path d="M8.300 6.200a4.500 4.500 0 1 1 5.500 5.500"/>"#;
    ARROW = "kd-arrow", r#"<path d="M4 16 15.500 4.500M8 4.500h7.500V12"/>"#;
    FRAME = "kd-frame", r#"<path d="M6 3v14M14 3v14M3 6h14M3 14h14"/>"#;
    PEN = "kd-pen", r#"<path d="M3 15.500c2.500-6 4-7.500 5-6.500s-2 5-.5 5.500S10.500 10 12 10.500s.300 3 1.500 3.500 2-.500 3.500-2"/>"#;
    MARKER = "kd-marker", r#"<path d="M7.500 11.500 13 4l3.500 2.800-5.800 7.200zM7.500 11.500l3.200 2.500-1.200 1.500H6.500zM3.500 17h9"/>"#;
    ERASER = "kd-eraser", r#"<path d="M8 16 3.800 11.800a1.500 1.500 0 0 1 0-2.100l5.900-5.900a1.500 1.500 0 0 1 2.100 0l4.400 4.400a1.500 1.500 0 0 1 0 2.100L10.500 16zM7 6.500l6.500 6.500M8 16h8.500"/>"#;
    LOCK = "kd-lock", r#"<rect x="4.500" y="9" width="11" height="8" rx="2"/><path d="M7 9V6.500a3 3 0 0 1 6 0V9"/>"#;
    UNLOCK = "kd-unlock", r#"<rect x="4.500" y="9" width="11" height="8" rx="2"/><path d="M7 9V6a3 3 0 0 1 5.700-1.300"/>"#;
    FRONT = "kd-front", r#"<rect x="7" y="3.500" width="9.500" height="9.500" rx="2" fill="currentColor" fill-opacity="0.250"/><path d="M4.500 7.500A1.500 1.500 0 0 0 3.500 9v6a1.500 1.500 0 0 0 1.500 1.500h6a1.500 1.500 0 0 0 1.500-1"/>"#;
    BACK = "kd-back", r#"<rect x="3.500" y="7" width="9.500" height="9.500" rx="2"/><path d="M7.500 4.500A1.500 1.500 0 0 1 9 3.500h6A1.500 1.500 0 0 1 16.500 5v6a1.500 1.500 0 0 1-1 1.400"/>"#;
    TO_LEFT = "kd-to-left", r#"<path d="M3.500 3.500v13"/><rect x="6" y="5" width="10" height="3.500" rx="1"/><rect x="6" y="11.500" width="6" height="3.500" rx="1"/>"#;
    TO_CENTRE = "kd-to-centre", r#"<path d="M10 3v2M10 8.500v3M10 15v2"/><rect x="4" y="5" width="12" height="3.500" rx="1"/><rect x="6.500" y="11.500" width="7" height="3.500" rx="1"/>"#;
    TO_RIGHT = "kd-to-right", r#"<path d="M16.500 3.500v13"/><rect x="4" y="5" width="10" height="3.500" rx="1"/><rect x="8" y="11.500" width="6" height="3.500" rx="1"/>"#;
    TO_TOP = "kd-to-top", r#"<path d="M3.500 3.500h13"/><rect x="5" y="6" width="3.500" height="10" rx="1"/><rect x="11.500" y="6" width="3.500" height="6" rx="1"/>"#;
    TO_MIDDLE = "kd-to-middle", r#"<path d="M3 10h2M8.500 10h3M15 10h2"/><rect x="5" y="4" width="3.500" height="12" rx="1"/><rect x="11.500" y="6.500" width="3.500" height="7" rx="1"/>"#;
    TO_BOTTOM = "kd-to-bottom", r#"<path d="M3.500 16.500h13"/><rect x="5" y="4" width="3.500" height="10" rx="1"/><rect x="11.500" y="8" width="3.500" height="6" rx="1"/>"#;
    SPREAD_ASIDE = "kd-spread-aside", r#"<path d="M3.500 4v12M16.500 4v12"/><rect x="8" y="5.500" width="4" height="9" rx="1"/>"#;
    SPREAD_DOWN = "kd-spread-down", r#"<path d="M4 3.500h12M4 16.500h12"/><rect x="5.500" y="8" width="9" height="4" rx="1"/>"#;
    CURVED = "kd-curved", r#"<path d="M3.500 15.500c7 0 5.500-11 12-11M12.500 2l3 2.500-3 2.500"/>"#;
    STRAIGHT = "kd-straight", r#"<path d="M3.500 15.500 15.500 4.500M11 4.200l4.500.3-.2 4.500"/>"#;
    CORNERED = "kd-cornered", r#"<path d="M3.500 15.500H10v-11h5.500M13 2l2.700 2.500L13 7"/>"#;
    PRESENT = "kd-present", r#"<rect x="3" y="3.500" width="14" height="10" rx="1.500"/><path d="M8.700 6.500v4l3.300-2zM10 13.500V17M7 17h6"/>"#;
    PICTURE = "kd-picture", r#"<rect x="3" y="4" width="14" height="12" rx="2.5"/><path d="M3.500 14l3.800-3.800a1.500 1.500 0 0 1 2.100 0L13.500 14.500M12 12.800l1.200-1.200a1.500 1.500 0 0 1 2.100 0L17 13.300"/><circle cx="12.800" cy="7.700" r="1.100"/>"#;
    FILE = "kd-file", r#"<path d="M11.500 3h-5A1.500 1.500 0 0 0 5 4.500v11A1.500 1.500 0 0 0 6.500 17h7a1.500 1.500 0 0 0 1.500-1.500v-9zM11.500 3v3.500H15M8 10.500h4M8 13.500h2.500"/>"#;
    SEVERAL = "kd-several", r#"<path d="M3.500 6.500v-3h3M10 3.500h1M14 3.500h2.500V6M16.500 10v1M16.500 14v2.500H14M11 16.500h-1M6 16.500H3.500V14M3.500 11v-1"/><path d="M7 10.200l2.200 2.200 4-4.600"/>"#;
}
