//! Icons available in generated apps.
//!
//! Generated apps depend only on `material-icons-core` (Apache-2.0), not on the 30 MB extended set.
//! `CORE_ICONS` is the list of names in that artifact; generated code is checked against it and unknown
//! icons are replaced before building (a frequent mistake of local models).
//!
//! `GLYPHS` are 24×24 path data from Material Icons (Apache-2.0, © Google) used for the launcher icon.

pub const CORE_ICONS: &[&str] = &[
    "AccountBox", "AccountCircle", "Add", "AddCircle", "ArrowBack", "ArrowDropDown", "ArrowForward", "Build", "Call", "Check",
    "CheckCircle", "Clear", "Close", "Create", "DateRange", "Delete", "Done", "Edit", "Email", "ExitToApp", "Face", "Favorite",
    "FavoriteBorder", "Home", "Info", "KeyboardArrowDown", "KeyboardArrowLeft", "KeyboardArrowRight", "KeyboardArrowUp", "List",
    "LocationOn", "Lock", "MailOutline", "Menu", "MoreVert", "Notifications", "Person", "Phone", "Place", "PlayArrow", "Refresh",
    "Search", "Send", "Settings", "Share", "ShoppingCart", "Star", "ThumbUp", "Warning",
];

pub fn is_core_icon(name: &str) -> bool {
    CORE_ICONS.contains(&name)
}

/// Closest core icon for a name a model invented (e.g. "FitnessCenter" -> "Favorite").
pub fn closest_core_icon(name: &str) -> &'static str {
    let n = name.to_lowercase();
    let map: &[(&str, &str)] = &[
        ("arrowback", "ArrowBack"), ("back", "ArrowBack"), ("forward", "ArrowForward"), ("next", "KeyboardArrowRight"),
        ("delete", "Delete"), ("remove", "Delete"), ("trash", "Delete"), ("edit", "Edit"), ("pencil", "Edit"), ("save", "Done"),
        ("check", "Check"), ("done", "Done"), ("task", "CheckCircle"), ("complete", "CheckCircle"), ("add", "Add"), ("plus", "Add"),
        ("search", "Search"), ("filter", "Menu"), ("sort", "Menu"), ("setting", "Settings"), ("tune", "Settings"), ("home", "Home"),
        ("dashboard", "Home"), ("person", "Person"), ("account", "AccountCircle"), ("profile", "AccountCircle"), ("user", "Person"),
        ("calendar", "DateRange"), ("date", "DateRange"), ("event", "DateRange"), ("history", "DateRange"), ("time", "DateRange"),
        ("schedule", "DateRange"), ("chart", "DateRange"), ("stat", "DateRange"), ("trend", "DateRange"), ("analytics", "DateRange"),
        ("favorite", "Favorite"), ("heart", "Favorite"), ("fitness", "Favorite"), ("health", "Favorite"), ("star", "Star"),
        ("cart", "ShoppingCart"), ("shop", "ShoppingCart"), ("store", "ShoppingCart"), ("mail", "Email"), ("message", "Email"),
        ("chat", "Send"), ("send", "Send"), ("phone", "Phone"), ("call", "Call"), ("location", "LocationOn"), ("map", "Place"),
        ("lock", "Lock"), ("login", "Lock"), ("logout", "ExitToApp"), ("exit", "ExitToApp"), ("notification", "Notifications"),
        ("alarm", "Notifications"), ("info", "Info"), ("help", "Info"), ("warning", "Warning"), ("error", "Warning"),
        ("play", "PlayArrow"), ("music", "PlayArrow"), ("refresh", "Refresh"), ("sync", "Refresh"), ("share", "Share"),
        ("close", "Close"), ("clear", "Clear"), ("list", "List"), ("menu", "Menu"), ("more", "MoreVert"), ("expand", "KeyboardArrowDown"),
        ("collapse", "KeyboardArrowUp"), ("like", "ThumbUp"), ("thumb", "ThumbUp"), ("build", "Build"), ("tool", "Build"), ("face", "Face"),
    ];
    map.iter().find(|(k, _)| n.contains(k)).map(|(_, v)| *v).unwrap_or("Star")
}

pub const GLYPHS: &[(&str, &str)] = &[
    ("check", "M9,16.17L4.83,12l-1.42,1.41L9,19 21,7l-1.41,-1.41z"),
    ("star", "M12,17.27L18.18,21l-1.64,-7.03L22,9.24l-7.19,-0.61L12,2 9.19,8.63 2,9.24l5.46,4.73L5.82,21z"),
    ("home", "M10,20v-6h4v6h5v-8h3L12,3 2,12h3v8z"),
    ("heart", "M12,21.35l-1.45,-1.32C5.4,15.36 2,12.28 2,8.5 2,5.42 4.42,3 7.5,3c1.74,0 3.41,0.81 4.5,2.09C13.09,3.81 14.76,3 16.5,3 19.58,3 22,5.42 22,8.5c0,3.78 -3.4,6.86 -8.55,11.54L12,21.35z"),
    ("chart", "M5,9.2h3V19H5V9.2zM10.6,5h2.8v14h-2.8V5zM16.2,13H19v6h-2.8V13z"),
    ("music", "M12,3v10.55c-0.59,-0.34 -1.27,-0.55 -2,-0.55 -2.21,0 -4,1.79 -4,4s1.79,4 4,4 4,-1.79 4,-4V7h4V3h-6z"),
    ("chat", "M20,2H4c-1.1,0 -1.99,0.9 -1.99,2L2,22l4,-4h14c1.1,0 2,-0.9 2,-2V4c0,-1.1 -0.9,-2 -2,-2z"),
    ("bolt", "M7,2v11h3v9l7,-12h-4l4,-8z"),
    ("note", "M14,2H6c-1.1,0 -2,0.9 -2,2v16c0,1.1 0.9,2 2,2h12c1.1,0 2,-0.9 2,-2V8l-6,-6zM16,18H8v-2h8v2zM16,14H8v-2h8v2zM13,9V3.5L18.5,9H13z"),
    ("cart", "M7,18c-1.1,0 -1.99,0.9 -1.99,2S5.9,22 7,22s2,-0.9 2,-2 -0.9,-2 -2,-2zM1,2v2h2l3.6,7.59 -1.35,2.45c-0.16,0.28 -0.25,0.61 -0.25,0.96 0,1.1 0.9,2 2,2h12v-2H7.42c-0.14,0 -0.25,-0.11 -0.25,-0.25l0.03,-0.12 0.9,-1.63h7.45c0.75,0 1.41,-0.41 1.75,-1.03l3.58,-6.49C21.25,4.82 20.76,4 20,4H5.21l-0.94,-2H1zM17,18c-1.1,0 -1.99,0.9 -1.99,2s0.89,2 1.99,2 2,-0.9 2,-2 -0.9,-2 -2,-2z"),
    ("sun", "M12,7c-2.76,0 -5,2.24 -5,5s2.24,5 5,5 5,-2.24 5,-5 -2.24,-5 -5,-5zM2,13h2c0.55,0 1,-0.45 1,-1s-0.45,-1 -1,-1H2c-0.55,0 -1,0.45 -1,1s0.45,1 1,1zM20,13h2c0.55,0 1,-0.45 1,-1s-0.45,-1 -1,-1h-2c-0.55,0 -1,0.45 -1,1s0.45,1 1,1zM11,2v2c0,0.55 0.45,1 1,1s1,-0.45 1,-1V2c0,-0.55 -0.45,-1 -1,-1s-1,0.45 -1,1zM11,20v2c0,0.55 0.45,1 1,1s1,-0.45 1,-1v-2c0,-0.55 -0.45,-1 -1,-1s-1,0.45 -1,1z"),
    ("calendar", "M19,4h-1V2h-2v2H8V2H6v2H5c-1.11,0 -1.99,0.9 -1.99,2L3,20c0,1.1 0.89,2 2,2h14c1.1,0 2,-0.9 2,-2V6c0,-1.1 -0.9,-2 -2,-2zM19,20H5V9h14v11z"),
    ("grid", "M4,8h4V4H4v4zM10,20h4v-4h-4v4zM4,20h4v-4H4v4zM4,14h4v-4H4v4zM10,14h4v-4h-4v4zM16,4v4h4V4h-4zM10,8h4V4h-4v4zM16,14h4v-4h-4v4zM16,20h4v-4h-4v4z"),
    ("dice", "M19,3H5C3.9,3 3,3.9 3,5v14c0,1.1 0.9,2 2,2h14c1.1,0 2,-0.9 2,-2V5C21,3.9 20.1,3 19,3zM7.5,18C6.67,18 6,17.33 6,16.5S6.67,15 7.5,15 9,15.67 9,16.5 8.33,18 7.5,18zM7.5,9C6.67,9 6,8.33 6,7.5S6.67,6 7.5,6 9,6.67 9,7.5 8.33,9 7.5,9zM12,13.5c-0.83,0 -1.5,-0.67 -1.5,-1.5s0.67,-1.5 1.5,-1.5 1.5,0.67 1.5,1.5 -0.67,1.5 -1.5,1.5zM16.5,18c-0.83,0 -1.5,-0.67 -1.5,-1.5s0.67,-1.5 1.5,-1.5 1.5,0.67 1.5,1.5 -0.67,1.5 -1.5,1.5zM16.5,9c-0.83,0 -1.5,-0.67 -1.5,-1.5S15.67,6 16.5,6 18,6.67 18,7.5 17.33,9 16.5,9z"),
];

pub fn glyph_path(name: &str) -> &'static str {
    GLYPHS.iter().find(|(g, _)| *g == name).map(|(_, p)| *p).unwrap_or(GLYPHS[1].1)
}
