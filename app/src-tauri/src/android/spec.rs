//! The application specification: the single source of truth from which the project is generated.
//! The AI proposes it as JSON; `normalize` turns whatever a (small) local model produced into a valid,
//! consistent spec, filling sensible defaults, and reports what it had to change.
use crate::android::design::DesignTokens;
use crate::android::icons::{is_core_icon, GLYPHS};
use crate::android::techconfig::{self, TechConfig};
use crate::security::{safe_name, valid_package};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Field {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: String, // String | Int | Long | Double | Boolean | Date | Choice | Relation
    #[serde(default)]
    pub required: bool,
    #[serde(default)]
    pub label: String,
    /// Choice: the allowed values (stored as text).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub options: Vec<String>,
    /// Relation: the entity this field points to (stored as that item's id, 0 = none).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

impl Field {
    pub fn simple(name: &str, ty: &str, required: bool, label: &str) -> Field {
        Field { name: name.into(), ty: ty.into(), required, label: label.into(), options: vec![], target: None }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Entity {
    pub name: String,
    pub fields: Vec<Field>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Screen {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    /// dashboard | list | form | detail | stats | settings | login | register | custom | designed
    pub kind: String,
    #[serde(default)]
    pub entity: Option<String>,
    #[serde(default)]
    pub in_bottom_nav: bool,
    #[serde(default = "default_icon")]
    pub icon: String,
    #[serde(default)]
    pub layout: String,
    /// Extra configuration for non-CRUD screens (calculator, counter, timer). None for CRUD screens.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool: Option<ToolSpec>,
}

/// Configuration for a "tool" screen: a calculator/converter, a counter, or a timer.
#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct ToolSpec {
    /// Input fields the user fills in (calculator/converter).
    #[serde(default)]
    pub inputs: Vec<ToolInput>,
    /// Computed results shown below the inputs (calculator/converter).
    #[serde(default)]
    pub outputs: Vec<ToolOutput>,
    /// Counter screen: the named counters (e.g. "Score", "Reps").
    #[serde(default)]
    pub counters: Vec<ToolCounter>,
    /// Timer screen: the default countdown length in seconds (0 = stopwatch counting up).
    #[serde(default)]
    pub duration_seconds: u32,
    /// Randomizer: a fixed list of options to pick from (e.g. "Heads", "Tails"). Empty = pick a number.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub items: Vec<String>,
    /// Randomizer number range (used when items is empty).
    #[serde(default)]
    pub min: i64,
    #[serde(default = "six")]
    pub max: i64,
}

fn six() -> i64 { 6 }

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct ToolInput {
    pub name: String,
    pub label: String,
    #[serde(default)]
    pub unit: String,
    #[serde(default)]
    pub default: f64,
    /// A fixed set of choices mapped to numeric values (a dropdown), e.g. unit conversion factors.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<ToolChoice>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct ToolChoice { pub label: String, pub value: f64 }

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct ToolOutput {
    pub label: String,
    /// Kotlin Double expression, already compiled from the plan's formula (safe; see android::expr).
    pub expression: String,
    #[serde(default)]
    pub unit: String,
    #[serde(default = "two")]
    pub decimals: u32,
}

fn two() -> u32 { 2 }

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct ToolCounter {
    pub name: String,
    #[serde(default)]
    pub step: f64,
    #[serde(default)]
    pub start: f64,
}

fn default_icon() -> String { "Star".into() }

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Feature {
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub screens: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AppSpec {
    pub name: String,
    pub package: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub overview: String,
    pub min_sdk: u32,
    pub target_sdk: u32,
    /// portrait | landscape | unspecified
    pub orientation: String,
    /// dark | light | system
    pub theme_mode: String,
    pub primary_color: String,
    pub secondary_color: String,
    /// Optional background color (#RRGGBB) overriding the style's background.
    #[serde(default)]
    pub background_color: Option<String>,
    pub design: DesignTokens,
    /// One of icons::GLYPHS
    pub icon_glyph: String,
    #[serde(default)]
    pub custom_icon_png: Option<String>,
    pub features: Vec<Feature>,
    pub screens: Vec<Screen>,
    pub entities: Vec<Entity>,
    pub start_screen: String,
    #[serde(default)]
    pub permissions: Vec<String>,
    #[serde(default)]
    pub external_integrations: Vec<String>,
    #[serde(default)]
    pub architecture: String,
    /// compose (default). xml is accepted in the spec but generation currently always uses Compose.
    #[serde(default = "compose")]
    pub ui_mode: String,
    /// Technical configuration chosen in the App Configuration Studio (defaults = recommended).
    #[serde(default)]
    pub tech: TechConfig,
}

fn compose() -> String { "compose".into() }

pub const SCREEN_KINDS: &[&str] = &["dashboard", "list", "form", "detail", "stats", "settings", "login", "register", "calculator", "counter", "timer", "randomizer", "tictactoe", "guess", "rps", "custom", "designed"];
pub const FIELD_TYPES: &[&str] = &["String", "Int", "Long", "Double", "Boolean", "Date", "Choice", "Relation"];
/// Permissions a generated app may request. Anything else is dropped and reported.
pub const ALLOWED_PERMISSIONS: &[&str] = &[
    "android.permission.INTERNET", "android.permission.ACCESS_NETWORK_STATE", "android.permission.POST_NOTIFICATIONS",
    "android.permission.VIBRATE", "android.permission.CAMERA", "android.permission.ACCESS_COARSE_LOCATION",
    "android.permission.ACCESS_FINE_LOCATION", "android.permission.RECORD_AUDIO", "android.permission.WAKE_LOCK",
    "android.permission.RECEIVE_BOOT_COMPLETED", "android.permission.SCHEDULE_EXACT_ALARM", "android.permission.READ_MEDIA_IMAGES",
];

/// Words that truly cannot be a Kotlin local `val` name. Tool input names are only renamed for these
/// (ordinary names like `value`, `from`, `to`, `count` are fine as locals, unlike entity fields).
const HARD_KEYWORDS: &[&str] = &["val", "var", "fun", "is", "in", "as", "if", "else", "when", "for", "while",
    "do", "class", "object", "this", "super", "return", "true", "false", "null", "package", "import",
    "interface", "throw", "try", "catch", "typealias", "typeof", "break", "continue"];

const KOTLIN_RESERVED: &[&str] = &[
    "as", "break", "class", "continue", "do", "else", "false", "for", "fun", "if", "in", "interface", "is", "null", "object",
    "package", "return", "super", "this", "throw", "true", "try", "typealias", "typeof", "val", "var", "when", "while",
    "id", "createdAt", "copy", "toString", "hashCode", "equals", "toJson", "value", "field",
];

/// Type names an entity may not use, because generated screens import them (Compose, Kotlin, java.util).
pub const RESERVED_TYPES: &[&str] = &[
    "Card", "Text", "Icon", "Button", "List", "Map", "Set", "String", "Int", "Long", "Double", "Float", "Boolean", "Char", "Byte",
    "Short", "Number", "Any", "Unit", "Nothing", "Result", "Pair", "Triple", "Array", "Collection", "Sequence", "Range", "Error",
    "Exception", "Color", "Shape", "Surface", "Scaffold", "Image", "Row", "Column", "Box", "Divider", "Badge", "Checkbox", "Switch",
    "Slider", "Tab", "Chip", "Snackbar", "Canvas", "Spacer", "Date", "Calendar", "Locale", "File", "Context", "Modifier", "Alignment",
    "Arrangement", "Brush", "Path", "Offset", "Size", "Rect", "Dp", "Typography", "Shapes", "Icons", "Routes", "AppData", "AppSettings",
    "AuthStore", "AppNavigator", "AppTokens", "AppTheme", "Formatters", "MainActivity", "State", "Composable", "Preview", "Menu",
    "Label", "Tooltip", "Dialog", "Popup", "Window", "Brush", "Duration", "Lazy", "Delegates", "Regex", "Comparator",
];

/// Configuration the user chose on the "Create Android App" screen. Empty values mean "let the AI decide".
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct UserConfig {
    pub name: String,
    pub package: String,
    pub description: String,
    pub min_sdk: u32,
    pub target_sdk: u32,
    pub primary_color: String,
    pub secondary_color: String,
    pub theme_mode: String,
    pub orientation: String,
    pub design_style: String,
    pub design: Option<DesignTokens>,
    pub custom_icon_png: Option<String>,
    pub ui_mode: String,
    /// Configuration from the App Configuration Studio; None = recommended defaults.
    #[serde(default)]
    pub tech: Option<TechConfig>,
}

pub fn lower_camel(s: &str) -> String {
    let p = safe_name(s);
    let mut c = p.chars();
    match c.next() {
        Some(f) => f.to_ascii_lowercase().to_string() + c.as_str(),
        None => "item".into(),
    }
}

/// Plural lower-camel name used for the repository property: Task -> tasks, Category -> categories.
pub fn repo_property(entity: &str) -> String {
    let base = lower_camel(entity);
    if base.ends_with('y') && !base.ends_with("ay") && !base.ends_with("ey") && !base.ends_with("oy") {
        format!("{}ies", &base[..base.len() - 1])
    } else if base.ends_with('s') || base.ends_with('x') || base.ends_with("ch") || base.ends_with("sh") {
        format!("{base}es")
    } else {
        format!("{base}s")
    }
}

fn s(v: &Value, k: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).unwrap_or("").trim().to_string()
}

fn valid_hex(c: &str) -> Option<String> {
    let c = c.trim();
    let c = c.strip_prefix('#').unwrap_or(c);
    if (c.len() == 6) && c.chars().all(|x| x.is_ascii_hexdigit()) {
        Some(format!("#{}", c.to_ascii_uppercase()))
    } else {
        None
    }
}

impl AppSpec {
    pub fn screen(&self, id: &str) -> Option<&Screen> { self.screens.iter().find(|s| s.id == id) }
    pub fn entity(&self, name: &str) -> Option<&Entity> { self.entities.iter().find(|e| e.name == name) }
    pub fn has_auth(&self) -> bool { self.screens.iter().any(|s| s.kind == "login") }
    pub fn bottom_nav(&self) -> Vec<&Screen> { self.screens.iter().filter(|s| s.in_bottom_nav).collect() }
    pub fn package_path(&self) -> String { self.package.replace('.', "/") }
    /// The screen of `kind` that works on `entity`, if any (used for "open the form for this item").
    pub fn screen_for(&self, kind: &str, entity: &str) -> Option<&Screen> {
        self.screens.iter().find(|s| s.kind == kind && s.entity.as_deref() == Some(entity))
    }
}

/// Build a valid spec from loose AI JSON plus the user's explicit choices (which always win).
/// Returns the spec and a list of human-readable notes about what was corrected.
pub fn normalize(raw: &Value, cfg: &UserConfig, prompt: &str) -> (AppSpec, Vec<String>) {
    let mut notes = vec![];
    let raw = raw.get("spec").unwrap_or(raw);

    // ---- identity
    let mut name = if !cfg.name.trim().is_empty() { cfg.name.trim().to_string() } else { s(raw, "name") };
    if name.is_empty() { name = "My App".into(); notes.push("No app name given; using 'My App'.".into()); }
    name.truncate(50);
    let ident = safe_name(&name).to_lowercase();
    let mut package = if !cfg.package.trim().is_empty() { cfg.package.trim().to_string() } else { s(raw, "package") };
    if !valid_package(&package) {
        let fallback = format!("com.localandroidstudio.{ident}");
        if !package.is_empty() { notes.push(format!("Package name '{package}' is not valid; using {fallback}.")); }
        package = fallback;
    }

    // ---- entities
    let entity_name = |raw_name: &str| -> String {
        let n = safe_name(raw_name);
        if RESERVED_TYPES.contains(&n.as_str()) { format!("{n}Item") } else { n }
    };
    let all_entities: Vec<String> = raw.get("entities").or_else(|| raw.get("data_model")).and_then(|x| x.as_array()).cloned().unwrap_or_default()
        .iter().map(|e| s(e, "name")).filter(|n| !n.is_empty()).map(|n| entity_name(&n)).collect();
    let mut entities: Vec<Entity> = vec![];
    let mut seen_e = HashSet::new();
    for e in raw.get("entities").or_else(|| raw.get("data_model")).and_then(|x| x.as_array()).cloned().unwrap_or_default() {
        let raw_name = s(&e, "name");
        if raw_name.is_empty() { continue; }
        let mut ename = safe_name(&raw_name);
        if RESERVED_TYPES.contains(&ename.as_str()) {
            notes.push(format!("Entity name {ename} clashes with a Kotlin/Compose type; renamed to {ename}Item."));
            ename = format!("{ename}Item");
        }
        if !seen_e.insert(ename.clone()) { continue; }
        let mut fields = vec![];
        let mut seen_f = HashSet::new();
        for f in e.get("fields").and_then(|x| x.as_array()).cloned().unwrap_or_default() {
            let (fname_raw, ty_raw, req, label) = if let Some(n) = f.as_str() {
                (n.to_string(), "String".to_string(), false, String::new())
            } else {
                (s(&f, "name"), s(&f, "type"), f.get("required").and_then(|x| x.as_bool()).unwrap_or(false), s(&f, "label"))
            };
            let mut fname = lower_camel(&fname_raw);
            if KOTLIN_RESERVED.contains(&fname.as_str()) {
                if fname == "id" || fname == "createdAt" { continue; } // always generated
                fname = format!("{fname}Value");
            }
            // choice options / relation target
            let mut options: Vec<String> = vec![];
            for o in f.get("options").and_then(|x| x.as_array()).cloned().unwrap_or_default() {
                if let Some(o) = o.as_str().map(|x| x.trim().to_string()).filter(|x| !x.is_empty() && x.len() <= 40) {
                    if !options.contains(&o) && options.len() < 12 { options.push(o); }
                }
            }
            let target_raw = f.get("target").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
            let tl = ty_raw.trim().to_lowercase();
            let typed_as_entity = all_entities.iter().find(|n| n.eq_ignore_ascii_case(&safe_name(&ty_raw)) && !ty_raw.trim().is_empty()).cloned();
            let wants_relation = matches!(tl.as_str(), "relation" | "reference" | "foreignkey" | "foreign_key" | "link" | "ref") || !target_raw.is_empty() || typed_as_entity.is_some();
            let (ty, target) = if wants_relation {
                let t = if !target_raw.is_empty() { entity_name(&target_raw) } else { typed_as_entity.clone().unwrap_or_default() };
                if all_entities.contains(&t) && t != ename {
                    if !fname.ends_with("Id") { fname = format!("{fname}Id"); }
                    ("Relation".to_string(), Some(t))
                } else {
                    notes.push(format!("Field {fname} of {ename} points to an unknown entity; stored as text."));
                    ("String".to_string(), None)
                }
            } else if matches!(tl.as_str(), "choice" | "enum" | "select" | "option" | "options" | "dropdown") || (options.len() >= 2 && matches!(tl.as_str(), "" | "string" | "text")) {
                if options.len() >= 2 { ("Choice".to_string(), None) } else { ("String".to_string(), None) }
            } else {
                (map_type(&ty_raw), None)
            };
            if ty != "Choice" { options.clear(); }
            if !seen_f.insert(fname.clone()) { continue; }
            let label = if label.is_empty() { humanize(fname.strip_suffix("Id").filter(|_| ty == "Relation").unwrap_or(&fname)) } else { label };
            fields.push(Field { name: fname, ty, required: req, label, options, target });
        }
        if fields.is_empty() {
            fields.push(Field::simple("title", "String", true, "Title"));
            notes.push(format!("Entity {ename} had no fields; added 'title'."));
        }
        if !fields.iter().any(|f| f.ty == "String") {
            fields.insert(0, Field::simple("title", "String", true, "Title"));
        }
        if entities.len() < 12 { entities.push(Entity { name: ename, fields }); }
    }

    // ---- screens
    let mut screens: Vec<Screen> = vec![];
    let mut seen_s = HashSet::new();
    for sc in raw.get("screens").and_then(|x| x.as_array()).cloned().unwrap_or_default() {
        let title = { let t = s(&sc, "title"); if t.is_empty() { s(&sc, "name") } else { t } };
        let id_raw = { let i = s(&sc, "id"); if i.is_empty() { title.clone() } else { i } };
        let id_trim = id_raw.trim().trim_end_matches("Screen").trim_end_matches("screen").trim();
        if id_trim.is_empty() { continue; }
        let mut id = safe_name(id_trim);
        if !seen_s.insert(id.clone()) { id = format!("{id}{}", screens.len() + 1); seen_s.insert(id.clone()); }
        let mut kind = s(&sc, "kind").to_lowercase();
        if !SCREEN_KINDS.contains(&kind.as_str()) {
            kind = guess_kind(&format!("{id} {title} {kind}"));
        }
        let mut entity = sc.get("entity").and_then(|x| x.as_str()).map(|x| x.trim()).filter(|x| !x.is_empty()).map(safe_name);
        if let Some(e) = &entity {
            if !entities.iter().any(|x| &x.name == e) { entity = None; }
        }
        if matches!(kind.as_str(), "list" | "form" | "detail") && entity.is_none() {
            entity = entities.first().map(|e| e.name.clone());
            if entity.is_none() { kind = "custom".into(); }
        }
        let mut icon = s(&sc, "icon");
        if !is_core_icon(&icon) { icon = default_icon_for(&kind).into(); }
        let (tool, tool_notes) = parse_tool(&kind, &sc);
        notes.extend(tool_notes);
        // a tool screen whose config could not be built falls back to a free-form custom screen
        let kind = if crate::android::generic::is_tool_kind(kind.as_str()) && tool.is_none() { "custom".to_string() } else { kind };
        screens.push(Screen {
            id: id.clone(),
            title: if title.is_empty() { humanize(&id) } else { title },
            description: s(&sc, "description"),
            kind,
            entity,
            in_bottom_nav: sc.get("in_bottom_nav").and_then(|x| x.as_bool()).unwrap_or(false),
            icon,
            layout: s(&sc, "layout"),
            tool,
        });
        if screens.len() >= 16 { notes.push("More than 16 screens proposed; kept the first 16.".into()); break; }
    }
    // Entities without any screen get a list + form so the data is reachable.
    for e in &entities {
        if !screens.iter().any(|s| s.entity.as_deref() == Some(&e.name) && s.kind == "list") {
            let id = format!("{}List", e.name);
            if seen_s.insert(id.clone()) {
                screens.push(Screen { id, title: format!("{}s", humanize(&e.name)), description: format!("All {} entries", humanize(&e.name).to_lowercase()),
                    kind: "list".into(), entity: Some(e.name.clone()), in_bottom_nav: true, icon: "List".into(), layout: String::new(), tool: None });
                notes.push(format!("Added a list screen for {}.", e.name));
            }
        }
        if !screens.iter().any(|s| s.entity.as_deref() == Some(&e.name) && s.kind == "form") {
            let id = format!("{}Edit", e.name);
            if seen_s.insert(id.clone()) {
                screens.push(Screen { id, title: format!("Edit {}", humanize(&e.name).to_lowercase()), description: String::new(),
                    kind: "form".into(), entity: Some(e.name.clone()), in_bottom_nav: false, icon: "Edit".into(), layout: String::new(), tool: None });
                notes.push(format!("Added an add/edit screen for {}.", e.name));
            }
        }
    }
    if screens.is_empty() {
        screens.push(Screen { id: "Home".into(), title: name.clone(), description: prompt.chars().take(200).collect(), kind: "custom".into(),
            entity: None, in_bottom_nav: false, icon: "Home".into(), layout: String::new(), tool: None });
        notes.push("No screens were proposed; added a Home screen.".into());
    }
    // login needs register and vice versa
    if screens.iter().any(|s| s.kind == "login") && !screens.iter().any(|s| s.kind == "register") {
        screens.push(Screen { tool: None, id: "Register".into(), title: "Create account".into(), description: String::new(), kind: "register".into(),
            entity: None, in_bottom_nav: false, icon: "Person".into(), layout: String::new() });
    }
    if screens.iter().any(|s| s.kind == "register") && !screens.iter().any(|s| s.kind == "login") {
        screens.push(Screen { tool: None, id: "Login".into(), title: "Sign in".into(), description: String::new(), kind: "login".into(),
            entity: None, in_bottom_nav: false, icon: "Lock".into(), layout: String::new() });
    }
    // bottom navigation: at most 5, never forms/detail/auth
    for sc in screens.iter_mut() {
        if matches!(sc.kind.as_str(), "form" | "detail" | "login" | "register") { sc.in_bottom_nav = false; }
    }
    let nav_count = screens.iter().filter(|s| s.in_bottom_nav).count();
    if nav_count > 5 {
        let mut n = 0;
        for sc in screens.iter_mut() { if sc.in_bottom_nav { n += 1; if n > 5 { sc.in_bottom_nav = false; } } }
        notes.push("Bottom navigation limited to 5 destinations.".into());
    }
    let tops: Vec<usize> = screens.iter().enumerate().filter(|(_, s)| matches!(s.kind.as_str(), "dashboard" | "list" | "stats" | "settings" | "custom")).map(|(i, _)| i).collect();
    if screens.iter().filter(|s| s.in_bottom_nav).count() == 1 && tops.len() >= 2 {
        for i in tops.iter().take(5) { screens[*i].in_bottom_nav = true; }
    }

    // ---- start screen
    let mut start = safe_name(&s(raw, "start_screen"));
    if !screens.iter().any(|s| s.id == start) || screens.iter().any(|s| s.id == start && matches!(s.kind.as_str(), "form" | "detail" | "register")) {
        start = screens.iter().find(|s| s.kind == "dashboard").or_else(|| screens.iter().find(|s| s.in_bottom_nav)).unwrap_or(&screens[0]).id.clone();
    }
    if let Some(login) = screens.iter().find(|s| s.kind == "login") {
        // The login screen decides itself whether a user is already signed in.
        start = login.id.clone();
    }

    // ---- features
    let mut features: Vec<Feature> = vec![];
    for f in raw.get("features").and_then(|x| x.as_array()).cloned().unwrap_or_default() {
        let (n, d, scr) = if let Some(t) = f.as_str() { (t.to_string(), String::new(), vec![]) } else {
            (s(&f, "name"), s(&f, "description"),
             f.get("screens").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(|v| safe_name(v.trim_end_matches("Screen")))).collect()).unwrap_or_default())
        };
        if n.is_empty() { continue; }
        let scr: Vec<String> = scr.into_iter().filter(|x: &String| screens.iter().any(|s| &s.id == x)).collect();
        features.push(Feature { name: n, description: d, screens: scr });
    }

    // ---- permissions
    let mut permissions = vec![];
    for p in raw.get("permissions").and_then(|x| x.as_array()).cloned().unwrap_or_default() {
        if let Some(p) = p.as_str() {
            let full = if p.contains('.') { p.to_string() } else { format!("android.permission.{}", p.to_uppercase()) };
            if ALLOWED_PERMISSIONS.contains(&full.as_str()) {
                if !permissions.contains(&full) { permissions.push(full); }
            } else {
                notes.push(format!("Permission {full} is not supported and was left out."));
            }
        }
    }

    // ---- technical configuration (App Configuration Studio)
    let tech_given = cfg.tech.clone().or_else(|| raw.get("tech").and_then(|t| serde_json::from_value::<TechConfig>(t.clone()).ok()));
    let tech_explicit = tech_given.is_some();
    let (mut tech, tech_notes) = techconfig::sanitize(&tech_given.unwrap_or_default());
    notes.extend(tech_notes);
    if tech.no_network {
        let before = permissions.len();
        permissions.retain(|p| !matches!(p.as_str(), "android.permission.INTERNET" | "android.permission.ACCESS_NETWORK_STATE"));
        if permissions.len() != before { notes.push("The configuration says “No internet access”, so the network permission was left out.".into()); }
    }
    // The erase button and the privacy overview live in the settings screen.
    if (tech.wipe_button || tech.privacy_report) && !screens.iter().any(|s| s.kind == "settings") {
        let in_nav = screens.iter().filter(|s| s.in_bottom_nav).count() < 5;
        let mut id = "Settings".to_string();
        while screens.iter().any(|s| s.id == id) { id.push('X'); }
        screens.push(Screen { id, title: "Settings".into(), description: "Privacy, erase all data and preferences".into(), kind: "settings".into(),
            entity: None, in_bottom_nav: in_nav, icon: "Settings".into(), layout: String::new(), tool: None });
        notes.push("Added a Settings screen for the privacy overview and the erase button.".into());
    }

    // ---- design
    let mut style = if !cfg.design_style.is_empty() { cfg.design_style.clone() } else {
        let st = s(raw.get("design").unwrap_or(&Value::Null), "style");
        if st.is_empty() { "material3".into() } else { st }
    };
    if tech_explicit && cfg.design.is_none() { style = techconfig::design_style(&tech, &style); }
    let mut design = cfg.design.clone().unwrap_or_else(|| DesignTokens::preset(&style));
    if tech_explicit {
        design.navigation = tech.navigation.clone();
    } else {
        // older projects: the design tokens decide the navigation
        tech.navigation = design.navigation.clone();
    }
    let primary = valid_hex(&cfg.primary_color).or_else(|| valid_hex(&s(raw, "primary_color"))).unwrap_or_else(|| design.default_primary.clone());
    let secondary = valid_hex(&cfg.secondary_color).or_else(|| valid_hex(&s(raw, "secondary_color"))).unwrap_or_else(|| design.default_secondary.clone());
    let mut theme_mode = pick(&cfg.theme_mode, &s(raw, "theme_mode"), &["dark", "light", "system"], if design.style == "gaming" { "dark" } else { "system" });
    if !tech.dark_mode && theme_mode != "light" {
        if tech_explicit && theme_mode == "dark" { notes.push("Dark mode is turned off in the configuration; the app uses the light theme.".into()); }
        theme_mode = "light".into();
    }
    let orientation = pick(&cfg.orientation, &s(raw, "orientation"), &["portrait", "landscape", "unspecified"], "unspecified");
    let mut glyph = s(raw, "icon_glyph");
    if !GLYPHS.iter().any(|(g, _)| *g == glyph) { glyph = guess_glyph(&format!("{name} {prompt}")).into(); }

    let min_sdk = if tech_explicit { tech.min_sdk } else if cfg.min_sdk >= 21 { cfg.min_sdk } else { raw.get("min_sdk").and_then(|x| x.as_u64()).map(|x| x as u32).filter(|x| (21..=35).contains(x)).unwrap_or(24) };
    let target_sdk = if cfg.target_sdk >= 30 { cfg.target_sdk.min(crate::android::versions::COMPILE_SDK) } else { crate::android::versions::TARGET_SDK };
    let min_sdk = min_sdk.min(target_sdk);
    tech.min_sdk = min_sdk;

    let integrations: Vec<String> = raw.get("external_integrations").and_then(|x| x.as_array())
        .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).filter(|x| !x.trim().is_empty()).collect()).unwrap_or_default();

    let spec = AppSpec {
        name,
        package,
        description: if !cfg.description.is_empty() { cfg.description.clone() } else { s(raw, "description") },
        overview: s(raw, "overview"),
        min_sdk,
        target_sdk,
        orientation,
        theme_mode,
        primary_color: primary,
        secondary_color: secondary,
        background_color: valid_hex(&s(raw, "background_color")),
        design,
        icon_glyph: glyph,
        custom_icon_png: cfg.custom_icon_png.clone(),
        features,
        screens,
        entities,
        start_screen: start,
        permissions,
        external_integrations: integrations,
        architecture: format!("Single-activity Jetpack Compose app, Navigation Compose, {}, {}, Material 3 theme generated from design tokens.",
            if tech.storage == "none" { "in-memory repositories (nothing is saved)" } else { "file-backed JSON repositories (org.json)" },
            if tech.architecture == "mvvm" { "one ViewModel per entity between screens and repositories (MVVM)" } else { "repositories exposed as StateFlow and used directly by screens" }),
        ui_mode: "compose".into(),
        tech,
    };
    if cfg.ui_mode == "xml" {
        notes.push("XML layout mode is not available yet; the app is generated with Jetpack Compose.".into());
    }
    (spec, notes)
}

/// Re-check a spec the user edited by hand (same rules as `normalize`).
pub fn revalidate(spec: &AppSpec) -> (AppSpec, Vec<String>) {
    let raw = serde_json::to_value(spec).unwrap_or_default();
    let cfg = UserConfig {
        name: spec.name.clone(), package: spec.package.clone(), description: spec.description.clone(),
        min_sdk: spec.min_sdk, target_sdk: spec.target_sdk, primary_color: spec.primary_color.clone(),
        secondary_color: spec.secondary_color.clone(), theme_mode: spec.theme_mode.clone(), orientation: spec.orientation.clone(),
        design_style: spec.design.style.clone(), design: Some(spec.design.clone()), custom_icon_png: spec.custom_icon_png.clone(),
        ui_mode: spec.ui_mode.clone(),
        // the design tokens (Design Studio) are the source of truth for navigation after creation
        tech: Some(TechConfig { navigation: spec.design.navigation.clone(), ..spec.tech.clone() }),
    };
    let (mut s2, notes) = normalize(&raw, &cfg, &spec.description);
    s2.overview = spec.overview.clone();
    (s2, notes)
}

fn pick(user: &str, ai: &str, allowed: &[&str], default: &str) -> String {
    for c in [user, ai] {
        let c = c.trim().to_lowercase();
        if allowed.contains(&c.as_str()) { return c; }
    }
    default.into()
}

pub fn map_type(t: &str) -> String {
    let t = t.trim().to_lowercase();
    match t.as_str() {
        "int" | "integer" | "number" | "count" => "Int",
        "long" => "Long",
        "double" | "float" | "decimal" | "money" | "currency" | "real" | "amount" | "price" => "Double",
        "bool" | "boolean" | "checkbox" | "flag" => "Boolean",
        "date" | "datetime" | "timestamp" | "time" | "localdate" | "instant" => "Date",
        _ => "String",
    }.into()
}

pub fn humanize(id: &str) -> String {
    let mut out = String::new();
    for (i, c) in id.chars().enumerate() {
        if c.is_uppercase() && i > 0 { out.push(' '); out.push(c.to_ascii_lowercase()); } else if i == 0 { out.push(c.to_ascii_uppercase()); } else { out.push(c); }
    }
    out
}

fn guess_kind(t: &str) -> String {
    let t = t.to_lowercase();
    let pairs = [("dashboard", "dashboard"), ("home", "dashboard"), ("overview", "dashboard"), ("stat", "stats"), ("chart", "stats"), ("progress", "stats"),
        ("analytic", "stats"), ("setting", "settings"), ("preference", "settings"), ("login", "login"), ("sign in", "login"), ("signin", "login"),
        ("register", "register"), ("sign up", "register"), ("signup", "register"), ("add", "form"), ("edit", "form"), ("create", "form"), ("new", "form"),
        ("form", "form"), ("detail", "detail"), ("history", "list"), ("list", "list"), ("all", "list")];
    pairs.iter().find(|(k, _)| t.contains(k)).map(|(_, v)| v.to_string()).unwrap_or_else(|| "custom".into())
}

fn default_icon_for(kind: &str) -> &'static str {
    match kind { "dashboard" => "Home", "list" => "List", "form" => "Edit", "detail" => "Info", "stats" => "DateRange",
        "settings" => "Settings", "login" => "Lock", "register" => "Person", _ => "Star" }
}

/// Replace whole-word occurrences of a variable name in a formula (used when an input name is a Kotlin keyword).
fn rename_var(formula: &str, from: &str, to: &str) -> String {
    let b = formula.as_bytes();
    let mut o = String::with_capacity(formula.len());
    let mut i = 0;
    let ident = |c: u8| (c as char).is_ascii_alphanumeric() || c == b'_';
    while i < b.len() {
        if formula[i..].starts_with(from)
            && (i == 0 || !ident(b[i - 1]))
            && (i + from.len() == b.len() || !ident(b[i + from.len()])) {
            o.push_str(to);
            i += from.len();
        } else {
            o.push(b[i] as char);
            i += 1;
        }
    }
    o
}

/// Build a ToolSpec from a calculator/counter/timer screen's JSON. Returns None when the configuration is
/// unusable (the caller then falls back to a custom screen). Formulas are compiled to safe Kotlin here.
fn parse_tool(kind: &str, sc: &Value) -> (Option<ToolSpec>, Vec<String>) {
    let mut notes = vec![];
    let obj = sc.get("tool").filter(|v| v.is_object()).unwrap_or(sc);
    match kind {
        "calculator" => {
            let mut inputs: Vec<ToolInput> = vec![];
            let mut seen = HashSet::new();
            let mut renames: Vec<(String, String)> = vec![];
            for i in obj.get("inputs").and_then(|x| x.as_array()).cloned().unwrap_or_default() {
                let raw = s(&i, "name");
                let orig = lower_camel(&raw);
                if orig.is_empty() || !orig.chars().next().map(|c| c.is_ascii_alphabetic() || c == '_').unwrap_or(false) { continue; }
                let mut name = orig.clone();
                if HARD_KEYWORDS.contains(&name.as_str()) { name = format!("{name}_"); }
                if name != orig { renames.push((orig.clone(), name.clone())); }
                if !seen.insert(name.clone()) { continue; }
                let choices: Vec<ToolChoice> = i.get("choices").and_then(|x| x.as_array()).cloned().unwrap_or_default().iter().filter_map(|c| {
                    let label = s(c, "label");
                    let value = c.get("value").and_then(|v| v.as_f64())?;
                    if label.is_empty() { None } else { Some(ToolChoice { label, value }) }
                }).collect();
                let label = { let l = s(&i, "label"); if l.is_empty() { humanize(&name) } else { l } };
                inputs.push(ToolInput { name, label, unit: s(&i, "unit"), default: i.get("default").and_then(|x| x.as_f64()).unwrap_or(0.0), choices });
                if inputs.len() >= 12 { break; }
            }
            if inputs.is_empty() { notes.push("A calculator screen had no usable inputs; used a free-form screen.".into()); return (None, notes); }
            let names: Vec<String> = inputs.iter().map(|i| i.name.clone()).collect();
            let mut outputs: Vec<ToolOutput> = vec![];
            for o in obj.get("outputs").and_then(|x| x.as_array()).cloned().unwrap_or_default() {
                let mut formula = { let f = s(&o, "expression"); if f.is_empty() { s(&o, "formula") } else { f } };
                for (orig, new) in &renames { formula = rename_var(&formula, orig, new); }
                let label = { let l = s(&o, "label"); if l.is_empty() { "Result".to_string() } else { l } };
                match crate::android::expr::compile(&formula, &names) {
                    Ok(kotlin) => outputs.push(ToolOutput { label, expression: kotlin, unit: s(&o, "unit"),
                        decimals: o.get("decimals").and_then(|x| x.as_u64()).unwrap_or(2).min(8) as u32 }),
                    Err(e) => notes.push(format!("Skipped the result \"{label}\": its formula could not be used ({e}).")),
                }
                if outputs.len() >= 8 { break; }
            }
            if outputs.is_empty() { notes.push("A calculator screen had no valid formula; used a free-form screen.".into()); return (None, notes); }
            (Some(ToolSpec { inputs, outputs, ..Default::default() }), notes)
        }
        "counter" => {
            let mut counters: Vec<ToolCounter> = vec![];
            let arr = obj.get("counters").and_then(|x| x.as_array()).cloned();
            if let Some(list) = arr {
                for c in list {
                    let name = { let n = s(&c, "name"); if n.is_empty() { continue } else { n } };
                    let step = c.get("step").and_then(|x| x.as_f64()).filter(|s| *s != 0.0).unwrap_or(1.0);
                    counters.push(ToolCounter { name, step, start: c.get("start").and_then(|x| x.as_f64()).unwrap_or(0.0) });
                    if counters.len() >= 8 { break; }
                }
            }
            if counters.is_empty() { counters.push(ToolCounter { name: "Count".into(), step: 1.0, start: 0.0 }); }
            (Some(ToolSpec { counters, ..Default::default() }), notes)
        }
        "timer" => {
            let d = obj.get("duration_seconds").and_then(|x| x.as_u64())
                .or_else(|| obj.get("minutes").and_then(|x| x.as_u64()).map(|m| m * 60))
                .unwrap_or(0).min(86_400) as u32;
            (Some(ToolSpec { duration_seconds: d, ..Default::default() }), notes)
        }
        "randomizer" => {
            let items: Vec<String> = obj.get("items").and_then(|x| x.as_array()).cloned().unwrap_or_default()
                .iter().filter_map(|i| i.as_str().map(|x| x.trim().to_string())).filter(|x| !x.is_empty() && x.len() <= 60).take(50).collect();
            let min = obj.get("min").and_then(|x| x.as_i64()).unwrap_or(1);
            let max = obj.get("max").and_then(|x| x.as_i64()).unwrap_or(6).max(min);
            (Some(ToolSpec { items, min, max, ..Default::default() }), notes)
        }
        // Simple games. Tic-tac-toe and rock-paper-scissors need no configuration; "guess the number"
        // reuses the min/max range (defaulting to 1..100).
        "tictactoe" | "rps" => (Some(ToolSpec::default()), notes),
        "guess" => {
            let min = obj.get("min").and_then(|x| x.as_i64()).unwrap_or(1);
            let max = obj.get("max").and_then(|x| x.as_i64()).unwrap_or(100).max(min + 1);
            (Some(ToolSpec { min, max, ..Default::default() }), notes)
        }
        _ => (None, notes),
    }
}

pub fn guess_glyph(t: &str) -> &'static str {
    let t = t.to_lowercase();
    let pairs = [("todo", "check"), ("to-do", "check"), ("task", "check"), ("habit", "check"), ("fitness", "bolt"), ("workout", "bolt"), ("sport", "bolt"),
        ("expense", "chart"), ("finance", "chart"), ("budget", "chart"), ("money", "chart"), ("dashboard", "chart"), ("shop", "cart"), ("commerce", "cart"),
        ("store", "cart"), ("chat", "chat"), ("message", "chat"), ("social", "chat"), ("note", "note"), ("journal", "note"), ("recipe", "heart"),
        ("health", "heart"), ("music", "music"), ("weather", "sun"), ("calendar", "calendar"), ("event", "calendar"), ("home", "home"),
        ("tic-tac-toe", "grid"), ("tictactoe", "grid"), ("noughts", "grid"), ("board game", "grid"),
        ("dice", "dice"), ("random", "dice"), ("rock paper", "dice"), ("scissors", "dice"), ("coin", "dice"), ("game", "dice"), ("play", "dice")];
    pairs.iter().find(|(k, _)| t.contains(k)).map(|(_, v)| *v).unwrap_or("star")
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn normalizes_messy_ai_output() {
        let raw = json!({
            "name": "Todo", "package": "Not A Package",
            "entities": [{"name": "task", "fields": [{"name": "Title", "type": "text", "required": true}, {"name": "done", "type": "bool"}, {"name":"class","type":"string"}, "notes"]}],
            "screens": [{"id": "DashboardScreen", "title": "Dashboard", "kind": "home", "in_bottom_nav": true},
                        {"name": "Tasks", "kind": "list", "entity": "Task", "in_bottom_nav": true, "icon": "Nonexistent"},
                        {"name": "Weird", "kind": "???", "entity": "Ghost"}],
            "permissions": ["INTERNET", "READ_CONTACTS"],
            "start_screen": "Nope"
        });
        let (s, notes) = normalize(&raw, &UserConfig::default(), "a todo app");
        assert_eq!(s.package, "com.localandroidstudio.todo");
        assert_eq!(s.entities[0].name, "Task");
        assert_eq!(s.entities[0].fields[1].ty, "Boolean");
        assert_eq!(s.entities[0].fields[2].name, "classValue");
        assert_eq!(s.screens[0].kind, "dashboard");
        assert_eq!(s.screens[1].icon, "List");
        assert!(s.screen("TaskEdit").is_some(), "form added for entity");
        assert_eq!(s.start_screen, "Dashboard");
        // privacy-first default: no internet access, so the network permission is dropped (with a note)
        assert!(s.permissions.is_empty());
        assert!(notes.iter().any(|n| n.contains("No internet access")));
        assert!(notes.iter().any(|n| n.contains("READ_CONTACTS")));
        let allow = UserConfig { tech: Some(TechConfig { no_network: false, ..Default::default() }), ..Default::default() };
        let (s2, _) = normalize(&raw, &allow, "todo");
        assert_eq!(s2.permissions, vec!["android.permission.INTERNET"]);
        assert_eq!(s.icon_glyph, "check");
    }

    #[test]
    fn games_get_distinctive_glyphs() {
        // the launcher glyph should fit the app, so game apps don't all share the generic "star"
        assert_eq!(guess_glyph("Tic-Tac-Toe"), "grid");
        assert_eq!(guess_glyph("Rock Paper Scissors"), "dice");
        assert_eq!(guess_glyph("Dice Roller"), "dice");
        // every glyph guess_glyph can return must exist in the launcher glyph set
        for name in ["grid", "dice", "star", "check", "chart", "cart", "dice"] {
            assert!(crate::android::icons::GLYPHS.iter().any(|(g, _)| *g == name), "missing glyph {name}");
        }
    }

    #[test]
    fn user_config_wins() {
        let cfg = UserConfig { name: "Fit".into(), package: "org.me.fit".into(), primary_color: "#112233".into(), theme_mode: "dark".into(), ..Default::default() };
        let (s, _) = normalize(&json!({"name": "X", "primary_color": "#FFFFFF"}), &cfg, "");
        assert_eq!(s.name, "Fit");
        assert_eq!(s.package, "org.me.fit");
        assert_eq!(s.primary_color, "#112233");
        assert_eq!(s.theme_mode, "dark");
        // a Home screen, plus a Settings screen for the privacy overview and the erase button
        assert_eq!(s.screens.len(), 2);
        assert!(s.screens.iter().any(|x| x.kind == "settings"));
    }

    #[test]
    fn choices_and_relations() {
        let raw = json!({"entities": [
            {"name": "Category", "fields": [{"name": "name", "type": "String"}]},
            {"name": "Expense", "fields": [
                {"name": "title", "type": "String"},
                {"name": "category", "type": "Category"},
                {"name": "project", "type": "relation", "target": "Ghost"},
                {"name": "kind", "type": "choice", "options": ["Cash", "Card", "Card", " "]},
                {"name": "priority", "type": "String", "options": ["Low", "High"]},
                {"name": "single", "type": "enum", "options": ["Only"]}]}]}) ;
        let (s, notes) = normalize(&raw, &UserConfig::default(), "");
        let e = s.entity("Expense").unwrap();
        let get = |n: &str| e.fields.iter().find(|f| f.name == n).unwrap().clone();
        assert_eq!(get("categoryId").ty, "Relation");
        assert_eq!(get("categoryId").target.as_deref(), Some("Category"));
        assert_eq!(get("categoryId").label, "Category");
        assert_eq!(get("project").ty, "String");
        assert!(notes.iter().any(|n| n.contains("unknown entity")));
        assert_eq!(get("kind").ty, "Choice");
        assert_eq!(get("kind").options, vec!["Cash", "Card"]);
        assert_eq!(get("priority").ty, "Choice");
        assert_eq!(get("single").ty, "String");
    }

    #[test]
    fn plurals() {
        assert_eq!(repo_property("Task"), "tasks");
        assert_eq!(repo_property("Category"), "categories");
        assert_eq!(repo_property("Box"), "boxes");
        assert_eq!(repo_property("Day"), "days");
    }

    #[test]
    fn auth_pairs() {
        let (s, _) = normalize(&json!({"screens": [{"id": "Login", "kind": "login"}, {"id": "Home", "kind": "dashboard"}]}), &UserConfig::default(), "");
        assert!(s.screens.iter().any(|x| x.kind == "register"));
        assert_eq!(s.start_screen, "Login");
    }
}
