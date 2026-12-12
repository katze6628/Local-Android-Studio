//! App Configuration Studio: the technical choices a user makes before an app is generated.
//!
//! Every option has a status. Only options with status `Available` are implemented by the generator and
//! can be selected; the others are shown (with their pros and cons) but are refused by `check`, so the
//! app never promises a technology it does not produce. `check` also reports combinations that do not
//! work or are risky. The chosen configuration is stored in the spec (`AppSpec::tech`), used by the
//! generator and the AI contract, and verified after generation (`pipeline::project_check`).
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
#[serde(default)]
pub struct TechConfig {
    /// beginner | advanced (only changes how the studio is shown; beginner uses the recommended values)
    pub mode: String,
    /// kotlin | java
    pub language: String,
    /// compose | xml
    pub ui: String,
    /// json | none | room | sqlite | datastore
    pub storage: String,
    /// simple | mvvm | clean
    pub architecture: String,
    pub min_sdk: u32,
    /// material3 | minimalist | modern | custom
    pub design: String,
    /// bottom | drawer | tabs | rail | none
    pub navigation: String,
    pub unit_tests: bool,
    pub ui_tests: bool,
    pub offline: bool,
    pub api: bool,
    pub multilingual: bool,
    pub dark_mode: bool,
    // ---- security & privacy
    /// Encrypt stored data (AES-256-GCM, key in the Android Keystore).
    pub encrypt_data: bool,
    /// Exclude the app's data from cloud backups and device-to-device transfer.
    pub no_backup: bool,
    /// The app has no internet permission at all (verified in the APK).
    pub no_network: bool,
    /// "Erase all data" in the settings (also destroys the encryption key).
    pub wipe_button: bool,
    /// Privacy overview in the app's settings and PRIVACY.md in the project.
    pub privacy_report: bool,
    /// none | pin | pin_biometric
    pub app_lock: String,
    /// FLAG_SECURE: no screenshots, screen recording or preview in recent apps.
    pub block_screenshots: bool,
    /// Minimal attack surface: only the start screen reachable from outside, no task hijacking, no cleartext
    /// traffic, touches ignored while another app draws over this one.
    pub hardened: bool,
    /// The keyboard is asked not to learn or suggest from what is typed.
    pub incognito_keyboard: bool,
    /// Erase everything after 10 wrong PINs (needs the app lock).
    pub wipe_after_failures: bool,
    /// A second "duress" PIN that silently erases everything (needs the app lock).
    pub duress_pin: bool,
    /// off | 30d | 90d | 365d — automatically delete items older than this.
    pub retention: String,
}

impl Default for TechConfig {
    /// The recommended configuration (also what Beginner Mode uses): privacy-first. Projects created before
    /// the security options existed get them when they are regenerated; existing unencrypted data is read and
    /// re-saved encrypted.
    fn default() -> Self {
        TechConfig {
            mode: "beginner".into(),
            language: "kotlin".into(),
            ui: "compose".into(),
            storage: "json".into(),
            architecture: "simple".into(),
            min_sdk: 24,
            design: "material3".into(),
            navigation: "bottom".into(),
            unit_tests: true,
            ui_tests: true,
            offline: true,
            api: false,
            multilingual: false,
            dark_mode: true,
            encrypt_data: true,
            no_backup: true,
            no_network: true,
            wipe_button: true,
            privacy_report: true,
            app_lock: "none".into(),
            block_screenshots: false,
            hardened: true,
            incognito_keyboard: true,
            wipe_after_failures: false,
            duress_pin: false,
            retention: "off".into(),
        }
    }
}

#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Available,
    Planned,
}

#[derive(Serialize, Clone)]
pub struct OptionInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub status: Status,
    pub summary: &'static str,
    pub pros: Vec<&'static str>,
    pub cons: Vec<&'static str>,
}

#[derive(Serialize, Clone)]
pub struct Category {
    /// the TechConfig field this category sets
    pub key: &'static str,
    pub label: &'static str,
    pub help: &'static str,
    /// one | many (many = independent on/off switches, each option id is a bool field)
    pub kind: &'static str,
    pub options: Vec<OptionInfo>,
}

fn opt(id: &'static str, label: &'static str, status: Status, summary: &'static str, pros: &[&'static str], cons: &[&'static str]) -> OptionInfo {
    OptionInfo { id, label, status, summary, pros: pros.to_vec(), cons: cons.to_vec() }
}

use Status::{Available as A, Planned as P};

/// The full catalogue shown in the studio.
pub fn catalog() -> Vec<Category> {
    vec![
        Category { key: "language", label: "Programming language", kind: "one", help: "The language the app's source code is written in.", options: vec![
            opt("kotlin", "Kotlin", A, "Google's recommended language for Android.",
                &["Official first choice for new Android apps", "Shorter, safer code (null safety)", "Required for Jetpack Compose"],
                &["Slightly slower builds than Java"]),
            opt("java", "Java", P, "The classic Android language.",
                &["Very widely known", "Huge amount of older examples"],
                &["Not generated yet", "Cannot be used with Jetpack Compose", "More code for the same result"]),
        ]},
        Category { key: "ui", label: "UI framework", kind: "one", help: "How screens are built.", options: vec![
            opt("compose", "Jetpack Compose", A, "Modern declarative UI toolkit.",
                &["Current Android standard", "Less code, live state updates", "Material 3 built in"],
                &["Larger APK than plain Views (about 2–4 MB)"]),
            opt("xml", "XML Views", P, "Traditional layouts in XML files.",
                &["Mature, well documented", "Slightly smaller APK"],
                &["Not generated yet", "More files and boilerplate", "Google no longer recommends it for new apps"]),
        ]},
        Category { key: "storage", label: "Data storage", kind: "one", help: "Where the app keeps its data on the phone.", options: vec![
            opt("json", "Local files (JSON)", A, "Each list is saved as a small file in the app's private storage.",
                &["Data survives closing the app and restarting the phone", "No extra libraries, small APK", "Proven on a real phone"],
                &["Best for up to a few thousand items per list", "No complex queries"]),
            opt("none", "No database (memory only)", A, "Data lives only while the app is open.",
                &["Simplest and fastest", "Nothing is written to the phone"],
                &["Everything is lost when the app is closed", "Only suitable for calculators, demos and tools"]),
            opt("room", "Room", P, "Google's database library on top of SQLite.",
                &["Handles large amounts of data", "Fast queries and sorting in the database", "Database migrations"],
                &["Not generated yet (planned next)", "Adds a code generator (KSP) and build time"]),
            opt("sqlite", "SQLite (direct)", P, "Android's built-in database without a library.",
                &["No extra dependencies", "Full SQL control"],
                &["Not generated yet", "Manual, error-prone SQL code"]),
            opt("datastore", "DataStore", P, "Jetpack key-value/proto storage.",
                &["Safe asynchronous writes", "Good for settings"],
                &["Not generated yet", "Not meant for lists of records"]),
        ]},
        Category { key: "architecture", label: "Architecture", kind: "one", help: "How the code is organised.", options: vec![
            opt("simple", "Simple", A, "Screens talk directly to shared data repositories.",
                &["Fewest files, easiest to read", "Ideal for small and medium apps"],
                &["Logic and UI live closer together", "Harder to unit-test screen logic"]),
            opt("mvvm", "MVVM", A, "Every list gets a ViewModel between the screens and the data.",
                &["Google's recommended app architecture", "Screen state survives rotation", "Logic can be tested without the UI"],
                &["More files", "Slightly more to learn when you read the code"]),
            opt("clean", "Clean Architecture", P, "Separate domain, data and presentation layers with use cases.",
                &["Very structured for large teams and apps"],
                &["Not generated yet", "Much more code for small apps"]),
        ]},
        Category { key: "min_sdk", label: "Minimum Android version", kind: "number", help: "Older phones than this cannot install the app.", options: vec![] },
        Category { key: "design", label: "Design", kind: "one", help: "The overall look. Fine-tune it later in the Design Studio.", options: vec![
            opt("material3", "Material 3", A, "Google's current design system.",
                &["Familiar to every Android user", "Accessible colours and sizes"],
                &["Looks like many other apps"]),
            opt("minimalist", "Minimalist", A, "Lots of white space, few colours, flat surfaces.",
                &["Calm and clear", "Content stands out"],
                &["Can feel plain"]),
            opt("modern", "Modern", A, "Crisp cards, bold headings, strong accent colour.",
                &["Professional, app-store look"],
                &["Less playful"]),
            opt("custom", "Custom", A, "Use the design style and tokens you chose above.",
                &["Full control over colours, corners, spacing and fonts"],
                &["More choices to make"]),
        ]},
        Category { key: "navigation", label: "Navigation", kind: "one", help: "How people move between the main screens.", options: vec![
            opt("bottom", "Bottom navigation", A, "A bar with icons at the bottom.",
                &["Easy to reach with one thumb", "Android standard for 3–5 main screens"],
                &["Takes vertical space", "Not more than 5 main screens"]),
            opt("drawer", "Navigation drawer", A, "A side menu that opens from a menu button.",
                &["Room for many main screens", "Full screen height for content"],
                &["Main screens are hidden behind a menu", "One extra tap"]),
            opt("tabs", "Tabs", A, "Tabs at the top of the screen.",
                &["All main screens visible at once", "Quick switching"],
                &["Best for 2–4 main screens", "Hard to reach on tall phones"]),
            opt("rail", "Navigation rail", A, "A vertical icon bar on the left.",
                &["Ideal for tablets and landscape"],
                &["Takes horizontal space on phones"]),
            opt("none", "No navigation bar", A, "Screens are opened with buttons only.",
                &["Maximum space for content"],
                &["Users must find their way via buttons"]),
        ]},
        Category { key: "tests", label: "Tests", kind: "many", help: "Automatic checks generated with the app.", options: vec![
            opt("unit_tests", "Unit tests", A, "Fast tests of the app's logic that run on the computer.",
                &["Run during every build", "Catch mistakes in formatting and calculations"],
                &["Slightly longer builds"]),
            opt("ui_tests", "UI tests", A, "Tests that start the app on a phone or emulator: the app opens, every main screen can be reached and data survives a restart.",
                &["Proves the app really works on a device"],
                &["Need a connected phone or emulator to run"]),
        ]},
        Category { key: "extras", label: "Extra functionality", kind: "many", help: "Optional capabilities.", options: vec![
            opt("offline", "Offline support", A, "The app works without internet; all data stays on the phone.",
                &["Works everywhere, no account or server", "Private by design"],
                &["No sync between devices"]),
            opt("dark_mode", "Dark mode", A, "Follows the phone's light/dark setting and can be switched in the app's settings.",
                &["Easier on the eyes at night", "Saves battery on OLED screens"],
                &["None worth mentioning"]),
            opt("api", "API integrations", P, "Fetch data from web services.",
                &["Live data (weather, prices, …)"],
                &["Not generated yet", "Needs internet and often an API key"]),
            opt("multilingual", "Multiple languages", P, "Texts in several languages.",
                &["Reach more users"],
                &["Not generated yet", "Every text must be translated"]),
        ]},
        Category { key: "security", label: "Security & privacy", kind: "many", help: "How the app protects the people who use it. Each choice is checked automatically after the build.", options: vec![
            opt("encrypt_data", "Encrypted storage", A, "Everything the app saves is encrypted with AES-256-GCM; the key lives in the Android Keystore (hardware-backed on most phones) and never leaves it.",
                &["Files are unreadable without the phone's key, also in backups or on a rooted phone", "Existing unencrypted data is converted automatically", "Checked on the emulator: the saved file is not readable"],
                &["Data cannot be moved to another phone (the key stays on this one)", "Slightly slower saving (not noticeable for normal lists)"]),
            opt("no_backup", "No backups", A, "The app's data is never copied to cloud backups or to a new phone.",
                &["Data never ends up on servers or another device", "Checked in the APK manifest"],
                &["Data is gone when the app is uninstalled or the phone is lost"]),
            opt("no_network", "No internet access", A, "The app has no internet permission at all, so it cannot send anything anywhere.",
                &["Strongest guarantee that nothing leaves the phone", "Checked in the APK: no network permission", "Network permissions from libraries are removed too"],
                &["No online features (sync, web data, updates from a server)"]),
            opt("wipe_button", "Erase all data button", A, "A button in the settings that deletes every item, every setting and the encryption key.",
                &["Users can remove everything in one step", "Destroying the key makes leftovers unreadable"],
                &["Cannot be undone (the app asks for confirmation)"]),
            opt("hardened", "Minimal attack surface", A, "Only the start screen can be opened by other apps, no task hijacking (StrandHogg), unencrypted network traffic forbidden, and taps are ignored while another app draws over this one (tapjacking).",
                &["Closes the most common ways other apps attack an app", "Checked in the APK: every other component is closed"],
                &["Other apps cannot share content into this app"]),
            opt("incognito_keyboard", "Incognito keyboard", A, "Every text field asks the keyboard not to learn, remember or suggest what is typed.",
                &["What you type does not end up in the keyboard's dictionary or cloud", "Works with every text field in the app"],
                &["No word suggestions or autocorrect", "A keyboard app can still ignore the request; use a trusted keyboard"]),
            opt("block_screenshots", "Block screenshots", A, "No screenshots or screen recordings, and the app's content is hidden in the recent-apps overview.",
                &["Content cannot be captured by screenshots, recordings or casting", "Nothing visible when switching apps"],
                &["Users cannot take screenshots of their own data either"]),
            opt("wipe_after_failures", "Erase after 10 wrong PINs", A, "After 10 wrong PINs in a row everything is erased, including the encryption key.",
                &["Guessing the PIN is useless", "Waiting times between attempts make guessing even slower"],
                &["A forgotten PIN means losing the data", "Needs the app lock"]),
            opt("duress_pin", "Duress PIN", A, "A second PIN that looks like it unlocks the app but silently erases everything first.",
                &["Protection when someone forces you to unlock", "Nothing shows that data was erased"],
                &["Typing it by mistake erases your data", "Needs the app lock"]),
            opt("privacy_report", "Privacy report", A, "A privacy overview in the app's settings and a PRIVACY.md in the project: what is stored, where, and what the app can not do.",
                &["Users see exactly what happens with their data", "Generated from the configuration and checked against the APK"],
                &["None worth mentioning"]),
        ]},
        Category { key: "retention", label: "Automatic clean-up", kind: "one", help: "Delete items automatically once they reach a certain age (data minimization).", options: vec![
            opt("off", "Keep everything", A, "Items stay until the user deletes them.",
                &["Nothing is lost by itself"],
                &["Old data keeps piling up on the phone"]),
            opt("30d", "Delete after 30 days", A, "Items older than 30 days are removed when the app opens.",
                &["Very little data is ever kept", "Less to lose if the phone is lost"],
                &["Old items disappear automatically"]),
            opt("90d", "Delete after 90 days", A, "Items older than 90 days are removed when the app opens.",
                &["A good balance of history and minimization"],
                &["Items older than three months disappear"]),
            opt("365d", "Delete after 1 year", A, "Items older than a year are removed when the app opens.",
                &["Keeps a year of history, no more"],
                &["Items older than a year disappear"]),
        ]},
        Category { key: "app_lock", label: "App lock", kind: "one", help: "Protect the app with its own PIN. It locks every time the app leaves the screen.", options: vec![
            opt("none", "No app lock", A, "The app opens directly; the phone's own screen lock protects it.",
                &["Fastest to use"],
                &["Anyone with the unlocked phone can open the app"]),
            opt("pin", "PIN", A, "A PIN of at least 6 digits, stored as a PBKDF2 hash. Waiting times grow after wrong attempts, also after restarting the app.",
                &["Protects the app even when the phone is unlocked", "Guessing is slowed down"],
                &["One more step every time you open the app"]),
            opt("pin_biometric", "PIN + fingerprint", A, "Unlock with your fingerprint (strong biometrics only), with the PIN as fallback.",
                &["Quick and still protected", "Only strong (class 3) biometrics are accepted"],
                &["Adds the AndroidX Biometric library (Apache-2.0)"]),
        ]},
    ]
}

/// Lowest/highest minimum SDK the generator supports and is tested with.
pub const MIN_SDK_RANGE: (u32, u32) = (24, 35);

/// Retention in days (0 = keep forever).
pub fn retention_days(c: &TechConfig) -> u32 {
    match c.retention.as_str() { "30d" => 30, "90d" => 90, "365d" => 365, _ => 0 }
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Issue {
    /// error (blocks generation) | warning | info
    pub level: &'static str,
    /// the TechConfig field(s) involved
    pub fields: Vec<&'static str>,
    pub message: String,
}

fn status_of(key: &str, id: &str) -> Option<(Status, &'static str)> {
    catalog().into_iter().find(|c| c.key == key)?.options.into_iter().find(|o| o.id == id).map(|o| (o.status, o.label))
}

/// Check a configuration. `main_screens` is the number of screens in the main navigation (0 if unknown),
/// `target_sdk` the app's target SDK.
pub fn check(c: &TechConfig, main_screens: usize, target_sdk: u32) -> Vec<Issue> {
    let mut v = vec![];
    let mut err = |fields: Vec<&'static str>, m: String| v.push(Issue { level: "error", fields, message: m });
    for (key, id) in [("language", &c.language), ("ui", &c.ui), ("storage", &c.storage), ("architecture", &c.architecture), ("design", &c.design), ("navigation", &c.navigation)] {
        let key: &'static str = match key { "language" => "language", "ui" => "ui", "storage" => "storage", "architecture" => "architecture", "design" => "design", _ => "navigation" };
        match status_of(key, id) {
            None => err(vec![key], format!("Unknown {key} '{id}'.")),
            Some((Status::Planned, label)) => err(vec![key], format!("{label} is not implemented yet. Choose an available option.")),
            _ => {}
        }
    }
    for (flag, on) in [("api", c.api), ("multilingual", c.multilingual)] {
        if on {
            let label = if flag == "api" { "API integrations" } else { "Multiple languages" };
            err(vec![if flag == "api" { "api" } else { "multilingual" }], format!("{label} is not implemented yet. Turn it off."));
        }
    }
    if c.language == "java" && c.ui == "compose" {
        err(vec!["language", "ui"], "Jetpack Compose requires Kotlin; Java only works with XML Views.".into());
    }
    if c.min_sdk < MIN_SDK_RANGE.0 || c.min_sdk > MIN_SDK_RANGE.1 {
        err(vec!["min_sdk"], format!("Minimum Android version must be between API {} and {}.", MIN_SDK_RANGE.0, MIN_SDK_RANGE.1));
    } else if target_sdk > 0 && c.min_sdk > target_sdk {
        err(vec!["min_sdk"], format!("Minimum Android version (API {}) is higher than the target version (API {target_sdk}).", c.min_sdk));
    }
    if !c.offline {
        err(vec!["offline"], "All generated apps work offline; turning offline support off is not possible (there is no online mode yet).".into());
    }
    let mut warn = |level: &'static str, fields: Vec<&'static str>, m: &str| v.push(Issue { level, fields, message: m.into() });
    if c.storage == "none" {
        warn("warning", vec!["storage"], "With 'No database' everything the user enters is lost when the app closes.");
        if c.ui_tests { warn("info", vec!["storage", "ui_tests"], "The UI tests will skip the 'data survives a restart' check, because nothing is stored."); }
    }
    if c.min_sdk >= 30 {
        warn("warning", vec!["min_sdk"], "A high minimum version excludes many older phones that are still in use.");
    }
    if c.navigation == "tabs" && main_screens > 4 {
        warn("warning", vec!["navigation"], "Tabs get cramped with more than 4 main screens; a drawer or bottom navigation fits better.");
    }
    if c.navigation == "bottom" && main_screens > 5 {
        warn("warning", vec!["navigation"], "Bottom navigation shows at most 5 items comfortably; consider a drawer.");
    }
    if c.navigation == "drawer" && main_screens > 0 && main_screens <= 2 {
        warn("info", vec!["navigation"], "With only 1–2 main screens a drawer hides very little; tabs or bottom navigation are quicker.");
    }
    if c.navigation == "rail" {
        warn("info", vec!["navigation"], "A navigation rail is designed for tablets and landscape; on phones it narrows the content.");
    }
    if !c.unit_tests && !c.ui_tests {
        warn("warning", vec!["unit_tests", "ui_tests"], "Without tests the app's behaviour cannot be checked automatically after changes.");
    }
    if c.storage == "json" && !c.encrypt_data {
        warn("warning", vec!["encrypt_data"], "Data is saved as readable files; anyone with access to the phone's storage or a backup can read it.");
    }
    if c.storage == "none" && c.encrypt_data {
        warn("info", vec!["encrypt_data", "storage"], "Nothing is stored, so there is nothing to encrypt.");
    }
    if !c.no_backup && c.storage != "none" {
        warn("warning", vec!["no_backup"], "Android may copy the app's data into cloud backups or to a new phone.");
    }
    if !c.no_network {
        warn("info", vec!["no_network"], "The app may get internet access if its plan needs it; with “No internet access” this is impossible.");
    }
    if !matches!(c.app_lock.as_str(), "none" | "pin" | "pin_biometric") {
        warn("error", vec!["app_lock"], &format!("Unknown app lock '{}'.", c.app_lock));
    }
    if c.app_lock == "none" && (c.wipe_after_failures || c.duress_pin) {
        warn("error", vec!["app_lock", if c.duress_pin { "duress_pin" } else { "wipe_after_failures" }], "“Erase after 10 wrong PINs” and “Duress PIN” need the app lock.");
    }
    if c.app_lock != "none" && !c.wipe_button && c.duress_pin {
        warn("info", vec!["duress_pin"], "The duress PIN erases data even without the erase button.");
    }
    if c.app_lock != "none" && c.storage == "json" && !c.encrypt_data {
        warn("warning", vec!["app_lock", "encrypt_data"], "The app lock hides the screens, but without encrypted storage the files themselves are readable.");
    }
    if c.architecture == "mvvm" && c.storage == "none" {
        warn("info", vec!["architecture", "storage"], "MVVM keeps screen state during rotation, but data is still lost when the app closes.");
    }
    v
}

pub fn has_errors(issues: &[Issue]) -> bool {
    issues.iter().any(|i| i.level == "error")
}

/// Bring a configuration into the supported range without changing valid choices. Unknown or planned
/// values fall back to the recommended value; the returned notes say what was changed.
pub fn sanitize(c: &TechConfig) -> (TechConfig, Vec<String>) {
    let d = TechConfig::default();
    let mut out = c.clone();
    let mut notes = vec![];
    let mut fix = |key: &'static str, val: &mut String, def: &str| {
        if !matches!(status_of(key, val), Some((Status::Available, _))) {
            if !val.is_empty() { notes.push(format!("{key} '{val}' is not available; using '{def}'.")); }
            *val = def.to_string();
        }
    };
    fix("language", &mut out.language, &d.language);
    fix("ui", &mut out.ui, &d.ui);
    fix("storage", &mut out.storage, &d.storage);
    fix("architecture", &mut out.architecture, &d.architecture);
    fix("design", &mut out.design, &d.design);
    fix("navigation", &mut out.navigation, &d.navigation);
    if out.api { notes.push("API integrations are not available yet; turned off.".into()); out.api = false; }
    if out.multilingual { notes.push("Multiple languages are not available yet; turned off.".into()); out.multilingual = false; }
    if !out.offline { out.offline = true; }
    if !matches!(out.app_lock.as_str(), "none" | "pin" | "pin_biometric") { out.app_lock = "none".into(); }
    if !matches!(out.retention.as_str(), "off" | "30d" | "90d" | "365d") { out.retention = "off".into(); }
    if out.app_lock == "none" && (out.wipe_after_failures || out.duress_pin) {
        notes.push("Erase-after-wrong-PINs and the duress PIN need the app lock; they were turned off.".into());
        out.wipe_after_failures = false;
        out.duress_pin = false;
    }
    if out.min_sdk == 0 { out.min_sdk = d.min_sdk; }
    out.min_sdk = out.min_sdk.clamp(MIN_SDK_RANGE.0, MIN_SDK_RANGE.1);
    if !matches!(out.mode.as_str(), "beginner" | "advanced") { out.mode = "beginner".into(); }
    (out, notes)
}

/// The settings Beginner Mode picks automatically, with a short reason for each.
pub fn beginner(main_screens: usize) -> (TechConfig, Vec<String>) {
    let mut c = TechConfig::default();
    let mut why = vec![
        "Kotlin + Jetpack Compose: Google's recommended combination for new apps.".to_string(),
        "Local files: your data is kept after closing the app, without extra libraries.".to_string(),
        "Simple architecture: the fewest files, easy to understand and change.".to_string(),
        "Android 7.0 (API 24) and newer: runs on almost every phone in use.".to_string(),
        "Material 3 design with automatic dark mode.".to_string(),
        "Privacy first: encrypted storage, no backups, no internet access, an erase button and a privacy report.".to_string(),
        "Unit and UI tests: the app is checked automatically.".to_string(),
    ];
    if main_screens > 5 {
        c.navigation = "drawer".into();
        why.push(format!("Navigation drawer: {main_screens} main screens are too many for a bottom bar."));
    } else {
        why.push("Bottom navigation: the main screens are always one tap away.".into());
    }
    (c, why)
}

/// Built-in profiles (user profiles are stored in the database).
pub fn builtin_profiles() -> Vec<(&'static str, &'static str, TechConfig)> {
    let d = TechConfig::default();
    vec![
        ("Recommended", "What Beginner Mode uses: proven, simple, tested.", d.clone()),
        ("Structured (MVVM)", "ViewModels for every list, drawer navigation, all tests.",
            TechConfig { mode: "advanced".into(), architecture: "mvvm".into(), navigation: "drawer".into(), ..d.clone() }),
        ("Lightweight tool", "No stored data, tabs, no tests: for calculators and small tools.",
            TechConfig { mode: "advanced".into(), storage: "none".into(), navigation: "tabs".into(), unit_tests: false, ui_tests: false, encrypt_data: false, ..d.clone() }),
        ("Maximum privacy", "Every security and privacy option: PIN + fingerprint lock, duress PIN, erase after 10 wrong PINs, no screenshots, MVVM and all tests.",
            TechConfig { mode: "advanced".into(), architecture: "mvvm".into(), app_lock: "pin_biometric".into(), block_screenshots: true,
                wipe_after_failures: true, duress_pin: true, ..d.clone() }),
    ]
}

/// Plain-language summary used in the AI contract and the build report.
pub fn describe(c: &TechConfig) -> String {
    let label = |key: &str, id: &str| status_of(key, id).map(|(_, l)| l.to_string()).unwrap_or_else(|| id.to_string());
    let mut tests = vec![];
    if c.unit_tests { tests.push("unit tests"); }
    if c.ui_tests { tests.push("UI tests"); }
    let mut privacy = vec![];
    if c.encrypt_data && c.storage != "none" { privacy.push("encrypted storage"); }
    if c.no_backup { privacy.push("no backups"); }
    if c.no_network { privacy.push("no internet"); }
    if c.wipe_button { privacy.push("erase button"); }
    if c.privacy_report { privacy.push("privacy report"); }
    match c.app_lock.as_str() { "pin" => privacy.push("PIN lock"), "pin_biometric" => privacy.push("PIN + fingerprint lock"), _ => {} }
    if c.block_screenshots { privacy.push("no screenshots"); }
    if c.hardened { privacy.push("minimal attack surface"); }
    if c.incognito_keyboard { privacy.push("incognito keyboard"); }
    if c.wipe_after_failures { privacy.push("erase after 10 wrong PINs"); }
    if c.duress_pin { privacy.push("duress PIN"); }
    match c.retention.as_str() { "30d" => privacy.push("auto-delete after 30 days"), "90d" => privacy.push("auto-delete after 90 days"), "365d" => privacy.push("auto-delete after 1 year"), _ => {} }
    format!("{} + {}, storage: {}, architecture: {}, minimum API {}, design: {}, navigation: {}, tests: {}, dark mode: {}, privacy: {}",
        label("language", &c.language), label("ui", &c.ui), label("storage", &c.storage), label("architecture", &c.architecture),
        c.min_sdk, label("design", &c.design), label("navigation", &c.navigation),
        if tests.is_empty() { "none".to_string() } else { tests.join(" + ") }, if c.dark_mode { "on" } else { "off" },
        if privacy.is_empty() { "none".to_string() } else { privacy.join(", ") })
}

/// Map the studio's design choice to a design style id (custom keeps the user's style).
pub fn design_style(c: &TechConfig, current: &str) -> String {
    match c.design.as_str() {
        "material3" => "material3".into(),
        "minimalist" => "minimalist".into(),
        "modern" => "modern_saas".into(),
        _ => current.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recommended_is_valid_and_equals_old_behaviour() {
        let c = TechConfig::default();
        assert!(check(&c, 3, 35).is_empty(), "{:?}", check(&c, 3, 35));
        assert_eq!(c.storage, "json");
        assert_eq!(c.architecture, "simple");
    }

    #[test]
    fn planned_options_are_refused() {
        for (field, c) in [
            ("language", TechConfig { language: "java".into(), ..Default::default() }),
            ("ui", TechConfig { ui: "xml".into(), ..Default::default() }),
            ("storage", TechConfig { storage: "room".into(), ..Default::default() }),
            ("architecture", TechConfig { architecture: "clean".into(), ..Default::default() }),
            ("api", TechConfig { api: true, ..Default::default() }),
            ("multilingual", TechConfig { multilingual: true, ..Default::default() }),
        ] {
            let i = check(&c, 3, 35);
            assert!(i.iter().any(|x| x.level == "error" && x.fields.contains(&field)), "{field}: {i:?}");
            let (s, notes) = sanitize(&c);
            assert!(check(&s, 3, 35).iter().all(|x| x.level != "error"), "{field} after sanitize");
            assert!(!notes.is_empty());
        }
    }

    #[test]
    fn incompatible_and_risky_combinations() {
        let java_compose = TechConfig { language: "java".into(), ui: "compose".into(), ..Default::default() };
        assert!(check(&java_compose, 3, 35).iter().any(|i| i.fields == vec!["language", "ui"]));
        let low = TechConfig { min_sdk: 19, ..Default::default() };
        assert!(has_errors(&check(&low, 3, 35)));
        let above_target = TechConfig { min_sdk: 34, ..Default::default() };
        assert!(has_errors(&check(&above_target, 3, 33)));
        let tabs = TechConfig { navigation: "tabs".into(), ..Default::default() };
        assert!(check(&tabs, 6, 35).iter().any(|i| i.level == "warning" && i.fields == vec!["navigation"]));
        let mem = TechConfig { storage: "none".into(), ..Default::default() };
        assert!(check(&mem, 3, 35).iter().any(|i| i.level == "warning" && i.fields == vec!["storage"]));
        assert!(!has_errors(&check(&mem, 3, 35)));
    }

    #[test]
    fn every_option_has_pros_and_cons_and_profiles_are_valid() {
        for c in catalog() {
            for o in c.options {
                assert!(!o.pros.is_empty() && !o.cons.is_empty(), "{}.{}", c.key, o.id);
                if o.status == Status::Planned { assert!(o.cons.iter().any(|x| x.contains("Not generated yet")), "{}", o.id); }
            }
        }
        for (name, _, p) in builtin_profiles() {
            assert!(!has_errors(&check(&p, 3, 35)), "{name}");
        }
        assert_eq!(beginner(7).0.navigation, "drawer");
    }
}
