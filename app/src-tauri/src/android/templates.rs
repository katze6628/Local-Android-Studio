//! Template library: real starter apps. Each template is a spec; the project is generated with the
//! deterministic scaffold and baseline screens, so every template builds into a working APK without AI.
//! Afterwards the app can be changed with natural language like any other project.
//! All templates work offline and store their data locally on the device.
use crate::android::spec::{normalize, AppSpec, UserConfig};
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Serialize, Clone)]
pub struct TemplateInfo {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub description: &'static str,
    pub style: &'static str,
    pub primary: &'static str,
    pub screens: Vec<String>,
}

struct T {
    id: &'static str,
    name: &'static str,
    category: &'static str,
    description: &'static str,
    style: &'static str,
    primary: &'static str,
    secondary: &'static str,
    theme: &'static str,
    spec: fn() -> Value,
}

fn f(name: &str, ty: &str, req: bool) -> Value { json!({"name": name, "type": ty, "required": req}) }
/// A choice field: one of a few fixed values.
fn c(name: &str, options: &[&str]) -> Value { json!({"name": name, "type": "Choice", "options": options}) }
/// A relation field: points to an item of another entity.
fn r(name: &str, target: &str, req: bool) -> Value { json!({"name": name, "type": "Relation", "target": target, "required": req}) }

const TEMPLATES: &[T] = &[
    T { id: "fitness", name: "Fitness Tracker", category: "Fitness", description: "Log workouts with duration and calories, see weekly statistics and progress.",
        style: "material3", primary: "#E5484D", secondary: "#F76B15", theme: "dark", spec: || json!({
        "features": ["Workout log", "Weekly statistics", "Progress chart"],
        "entities": [{"name": "Workout", "fields": [f("name", "String", true), f("type", "String", false), f("minutes", "Int", false), f("calories", "Int", false), f("date", "Date", false), f("notes", "String", false)]}],
        "screens": [{"id": "Dashboard", "kind": "dashboard", "in_bottom_nav": true, "icon": "Home"}, {"id": "Workouts", "kind": "list", "entity": "Workout", "in_bottom_nav": true, "icon": "Favorite"},
            {"id": "WorkoutEdit", "kind": "form", "entity": "Workout"}, {"id": "Progress", "kind": "stats", "in_bottom_nav": true, "icon": "DateRange"}, {"id": "Settings", "kind": "settings", "in_bottom_nav": true, "icon": "Settings"}]}) },
    T { id: "finance", name: "Expense Tracker", category: "Finance", description: "Track expenses by category with totals, averages and a 7-day chart.",
        style: "modern_saas", primary: "#0F766E", secondary: "#F59E0B", theme: "system", spec: || json!({
        "features": ["Transactions", "Categories", "Spending statistics"],
        "entities": [{"name": "Expense", "fields": [f("description", "String", true), c("category", &["Groceries", "Transport", "Housing", "Fun", "Health", "Other"]), f("amount", "Double", true), f("date", "Date", false)]}],
        "screens": [{"id": "Dashboard", "kind": "dashboard", "in_bottom_nav": true}, {"id": "Transactions", "kind": "list", "entity": "Expense", "in_bottom_nav": true, "icon": "List"},
            {"id": "ExpenseEdit", "kind": "form", "entity": "Expense"}, {"id": "Statistics", "kind": "stats", "in_bottom_nav": true}, {"id": "Settings", "kind": "settings", "in_bottom_nav": true}]}) },
    T { id: "ecommerce", name: "Shop Catalog", category: "E-commerce", description: "Product catalog with prices and stock plus a shopping cart, stored locally.",
        style: "material_you", primary: "#7C3AED", secondary: "#EC4899", theme: "system", spec: || json!({
        "features": ["Product catalog", "Shopping cart"],
        "entities": [{"name": "Product", "fields": [f("name", "String", true), f("description", "String", false), f("price", "Double", true), f("stock", "Int", false)]},
                     {"name": "CartLine", "fields": [r("product", "Product", true), f("quantity", "Int", true), f("price", "Double", false), f("ordered", "Boolean", false)]}],
        "screens": [{"id": "Shop", "kind": "dashboard", "in_bottom_nav": true, "icon": "Home"}, {"id": "Products", "kind": "list", "entity": "Product", "in_bottom_nav": true, "icon": "List"},
            {"id": "ProductEdit", "kind": "form", "entity": "Product"}, {"id": "Cart", "kind": "list", "entity": "CartLine", "in_bottom_nav": true, "icon": "ShoppingCart"},
            {"id": "CartLineEdit", "kind": "form", "entity": "CartLine"}, {"id": "Settings", "kind": "settings", "in_bottom_nav": true}]}) },
    T { id: "chat", name: "Chat Journal", category: "Chat", description: "Conversations and messages kept on the device (offline, no server).",
        style: "ios", primary: "#007AFF", secondary: "#34C759", theme: "system", spec: || json!({
        "features": ["Conversations", "Messages"],
        "entities": [{"name": "Conversation", "fields": [f("title", "String", true), f("participant", "String", false), f("pinned", "Boolean", false)]},
                     {"name": "ChatMessage", "fields": [f("text", "String", true), r("conversation", "Conversation", false), f("fromMe", "Boolean", false), f("sentAt", "Date", false)]}],
        "screens": [{"id": "Conversations", "kind": "list", "entity": "Conversation", "in_bottom_nav": true, "icon": "Email"}, {"id": "ConversationDetail", "kind": "detail", "entity": "Conversation"}, {"id": "ConversationEdit", "kind": "form", "entity": "Conversation"},
            {"id": "Messages", "kind": "list", "entity": "ChatMessage", "in_bottom_nav": true, "icon": "Send"}, {"id": "MessageEdit", "kind": "form", "entity": "ChatMessage"},
            {"id": "Settings", "kind": "settings", "in_bottom_nav": true}]}) },
    T { id: "social", name: "Social Feed", category: "Social media", description: "A personal post feed with likes and a profile; local accounts.",
        style: "glassmorphism", primary: "#DB2777", secondary: "#6366F1", theme: "dark", spec: || json!({
        "features": ["Sign in", "Post feed", "Likes"],
        "entities": [{"name": "Post", "fields": [f("text", "String", true), f("author", "String", false), f("likes", "Int", false), f("liked", "Boolean", false)]}],
        "screens": [{"id": "Login", "kind": "login"}, {"id": "Register", "kind": "register"}, {"id": "Feed", "kind": "list", "entity": "Post", "in_bottom_nav": true, "icon": "Home"},
            {"id": "PostEdit", "kind": "form", "entity": "Post"}, {"id": "Activity", "kind": "stats", "in_bottom_nav": true, "icon": "ThumbUp"}, {"id": "Profile", "kind": "settings", "in_bottom_nav": true, "icon": "Person"}]}) },
    T { id: "notes", name: "Notes", category: "Notes", description: "Fast notes with search, pinning and labels.",
        style: "minimalist", primary: "#111111", secondary: "#F59E0B", theme: "system", spec: || json!({
        "features": ["Notes", "Search", "Pinned notes"],
        "entities": [{"name": "Note", "fields": [f("title", "String", true), f("content", "String", false), f("label", "String", false), f("pinned", "Boolean", false)]}],
        "screens": [{"id": "Notes", "kind": "list", "entity": "Note", "in_bottom_nav": true, "icon": "List"}, {"id": "NoteEdit", "kind": "form", "entity": "Note"},
            {"id": "Settings", "kind": "settings", "in_bottom_nav": true}]}) },
    T { id: "todo", name: "To-Do", category: "To-do", description: "Tasks with due dates, completion, filters and a dashboard.",
        style: "material3", primary: "#6750A4", secondary: "#625B71", theme: "dark", spec: || json!({
        "features": ["Add, edit and delete tasks", "Mark tasks completed", "Filter tasks", "Dashboard"],
        "entities": [{"name": "Task", "fields": [f("title", "String", true), f("notes", "String", false), f("done", "Boolean", false), f("dueDate", "Date", false), c("priority", &["Low", "Medium", "High"])]}],
        "screens": [{"id": "Dashboard", "kind": "dashboard", "in_bottom_nav": true}, {"id": "Tasks", "kind": "list", "entity": "Task", "in_bottom_nav": true, "icon": "CheckCircle"},
            {"id": "TaskEdit", "kind": "form", "entity": "Task"}, {"id": "Settings", "kind": "settings", "in_bottom_nav": true}]}) },
    T { id: "weather", name: "Weather Journal", category: "Weather", description: "Log local weather observations (temperature, conditions, rain) and see trends. Works offline; no weather service.",
        style: "material_you", primary: "#0284C7", secondary: "#F59E0B", theme: "system", spec: || json!({
        "features": ["Observations", "Temperature trends"],
        "entities": [{"name": "Observation", "fields": [f("place", "String", true), f("condition", "String", false), f("temperature", "Double", false), f("rain", "Boolean", false), f("date", "Date", false)]}],
        "screens": [{"id": "Today", "kind": "dashboard", "in_bottom_nav": true, "icon": "Home"}, {"id": "Observations", "kind": "list", "entity": "Observation", "in_bottom_nav": true, "icon": "Place"},
            {"id": "ObservationEdit", "kind": "form", "entity": "Observation"}, {"id": "Trends", "kind": "stats", "in_bottom_nav": true}]}) },
    T { id: "music", name: "Music Library", category: "Music", description: "Manage songs and playlists with ratings and favourites.",
        style: "gaming", primary: "#22D3EE", secondary: "#F472B6", theme: "dark", spec: || json!({
        "features": ["Song library", "Favourites", "Listening statistics"],
        "entities": [{"name": "Song", "fields": [f("title", "String", true), f("artist", "String", false), f("album", "String", false), f("rating", "Int", false), f("favorite", "Boolean", false)]}],
        "screens": [{"id": "Library", "kind": "list", "entity": "Song", "in_bottom_nav": true, "icon": "PlayArrow"}, {"id": "SongEdit", "kind": "form", "entity": "Song"},
            {"id": "Stats", "kind": "stats", "in_bottom_nav": true}, {"id": "Settings", "kind": "settings", "in_bottom_nav": true}]}) },
    T { id: "productivity", name: "Projects & Time", category: "Productivity", description: "Projects with logged hours, progress and weekly overview.",
        style: "dashboard", primary: "#2563EB", secondary: "#10B981", theme: "system", spec: || json!({
        "features": ["Projects", "Time entries", "Weekly overview"],
        "entities": [{"name": "Project", "fields": [f("name", "String", true), f("client", "String", false), f("finished", "Boolean", false)]},
                     {"name": "TimeEntry", "fields": [f("description", "String", true), r("project", "Project", true), f("hours", "Double", true), f("date", "Date", false)]}],
        "screens": [{"id": "Overview", "kind": "dashboard", "in_bottom_nav": true}, {"id": "Projects", "kind": "list", "entity": "Project", "in_bottom_nav": true, "icon": "Build"}, {"id": "ProjectDetail", "kind": "detail", "entity": "Project"},
            {"id": "ProjectEdit", "kind": "form", "entity": "Project"}, {"id": "Time", "kind": "list", "entity": "TimeEntry", "in_bottom_nav": true, "icon": "DateRange"},
            {"id": "TimeEntryEdit", "kind": "form", "entity": "TimeEntry"}, {"id": "Reports", "kind": "stats", "in_bottom_nav": true}]}) },
    T { id: "habits", name: "Habit Tracker", category: "Habit tracking", description: "Daily habits with check-offs, streak goals and statistics.",
        style: "neumorphism", primary: "#5B7DB1", secondary: "#E0A458", theme: "light", spec: || json!({
        "features": ["Habits", "Daily check-off", "Statistics"],
        "entities": [{"name": "Habit", "fields": [f("name", "String", true), f("goalPerWeek", "Int", false), f("doneToday", "Boolean", false), f("reminder", "String", false)]}],
        "screens": [{"id": "Today", "kind": "dashboard", "in_bottom_nav": true}, {"id": "Habits", "kind": "list", "entity": "Habit", "in_bottom_nav": true, "icon": "CheckCircle"},
            {"id": "HabitEdit", "kind": "form", "entity": "Habit"}, {"id": "Stats", "kind": "stats", "in_bottom_nav": true}, {"id": "Settings", "kind": "settings", "in_bottom_nav": true}]}) },
    T { id: "calendar", name: "Agenda", category: "Calendar", description: "Events with date, place and all-day flag in an agenda list.",
        style: "material3", primary: "#B3261E", secondary: "#7D5260", theme: "system", spec: || json!({
        "features": ["Events", "Agenda"],
        "entities": [{"name": "CalendarEvent", "fields": [f("title", "String", true), f("location", "String", false), f("date", "Date", true), f("allDay", "Boolean", false), f("notes", "String", false)]}],
        "screens": [{"id": "Agenda", "kind": "list", "entity": "CalendarEvent", "in_bottom_nav": true, "icon": "DateRange"}, {"id": "EventDetail", "kind": "detail", "entity": "CalendarEvent"},
            {"id": "EventEdit", "kind": "form", "entity": "CalendarEvent"}, {"id": "Overview", "kind": "stats", "in_bottom_nav": true}, {"id": "Settings", "kind": "settings", "in_bottom_nav": true}]}) },
    T { id: "recipes", name: "Recipes", category: "Recipes", description: "Recipe collection with ingredients, instructions, time and favourites.",
        style: "ios", primary: "#EA580C", secondary: "#65A30D", theme: "light", spec: || json!({
        "features": ["Recipes", "Favourites"],
        "entities": [{"name": "Recipe", "fields": [f("name", "String", true), c("category", &["Breakfast", "Lunch", "Dinner", "Dessert", "Snack"]), f("ingredients", "String", false), f("instructions", "String", false), f("minutes", "Int", false), f("servings", "Int", false), f("favorite", "Boolean", false)]}],
        "screens": [{"id": "Recipes", "kind": "list", "entity": "Recipe", "in_bottom_nav": true, "icon": "Favorite"}, {"id": "RecipeDetail", "kind": "detail", "entity": "Recipe"},
            {"id": "RecipeEdit", "kind": "form", "entity": "Recipe"}, {"id": "Settings", "kind": "settings", "in_bottom_nav": true}]}) },
    T { id: "dashboard", name: "KPI Dashboard", category: "Dashboard", description: "Record metrics and watch totals, averages and daily charts.",
        style: "dashboard", primary: "#0F766E", secondary: "#6366F1", theme: "dark", spec: || json!({
        "features": ["Metrics", "Charts", "Statistics"],
        "entities": [{"name": "Metric", "fields": [f("name", "String", true), f("value", "Double", true), f("unit", "String", false), f("date", "Date", false)]}],
        "screens": [{"id": "Dashboard", "kind": "dashboard", "in_bottom_nav": true}, {"id": "Metrics", "kind": "list", "entity": "Metric", "in_bottom_nav": true, "icon": "List"},
            {"id": "MetricEdit", "kind": "form", "entity": "Metric"}, {"id": "Analytics", "kind": "stats", "in_bottom_nav": true}]}) },
    T { id: "tipcalc", name: "Tip Calculator", category: "Tools", description: "Split a bill and work out the tip per person. A calculator app, not a list.",
        style: "minimalist", primary: "#0E9F6E", secondary: "#FBBF24", theme: "system", spec: || json!({
        "features": ["Tip calculation", "Split between people"],
        "screens": [{"id": "Tip", "kind": "calculator", "in_bottom_nav": true, "icon": "Star", "tool": {
            "inputs": [
                {"name": "bill", "label": "Bill amount", "unit": "", "default": 0},
                {"name": "tipPercent", "label": "Tip", "unit": "%", "default": 15},
                {"name": "people", "label": "People", "unit": "", "default": 1}],
            "outputs": [
                {"label": "Tip amount", "formula": "bill * tipPercent / 100", "decimals": 2},
                {"label": "Total", "formula": "bill * (1 + tipPercent / 100)", "decimals": 2},
                {"label": "Per person", "formula": "bill * (1 + tipPercent / 100) / max(people, 1)", "decimals": 2}]}},
            {"id": "Settings", "kind": "settings", "in_bottom_nav": true}]}) },
    T { id: "bmi", name: "BMI Calculator", category: "Tools", description: "Work out body mass index from weight and height.",
        style: "modern_saas", primary: "#2563EB", secondary: "#38BDF8", theme: "system", spec: || json!({
        "features": ["BMI calculation"],
        "screens": [{"id": "Bmi", "kind": "calculator", "in_bottom_nav": true, "icon": "Favorite", "tool": {
            "inputs": [
                {"name": "weight", "label": "Weight", "unit": "kg", "default": 70},
                {"name": "height", "label": "Height", "unit": "cm", "default": 175}],
            "outputs": [
                {"label": "BMI", "formula": "weight / pow(height / 100, 2)", "decimals": 1}]}},
            {"id": "Settings", "kind": "settings", "in_bottom_nav": true}]}) },
    T { id: "converter", name: "Length Converter", category: "Tools", description: "Convert a length between metres, kilometres, miles, feet and inches.",
        style: "minimalist", primary: "#7C3AED", secondary: "#F472B6", theme: "system", spec: || json!({
        "features": ["Unit conversion"],
        "screens": [{"id": "Convert", "kind": "calculator", "in_bottom_nav": true, "icon": "Build", "tool": {
            "inputs": [
                {"name": "value", "label": "Value", "unit": "", "default": 1},
                {"name": "from", "label": "From", "choices": [
                    {"label": "metres", "value": 1}, {"label": "kilometres", "value": 1000}, {"label": "miles", "value": 1609.344}, {"label": "feet", "value": 0.3048}, {"label": "inches", "value": 0.0254}]},
                {"name": "to", "label": "To", "choices": [
                    {"label": "metres", "value": 1}, {"label": "kilometres", "value": 1000}, {"label": "miles", "value": 1609.344}, {"label": "feet", "value": 0.3048}, {"label": "inches", "value": 0.0254}]}],
            "outputs": [
                {"label": "Result", "formula": "value * from / to", "decimals": 4}]}},
            {"id": "Settings", "kind": "settings", "in_bottom_nav": true}]}) },
    T { id: "pomodoro", name: "Pomodoro Timer", category: "Tools", description: "A 25-minute focus timer with start, pause and reset.",
        style: "modern_saas", primary: "#EF4444", secondary: "#F59E0B", theme: "dark", spec: || json!({
        "features": ["Focus timer"],
        "screens": [{"id": "Focus", "kind": "timer", "in_bottom_nav": true, "icon": "DateRange", "tool": {"duration_seconds": 1500}},
            {"id": "Settings", "kind": "settings", "in_bottom_nav": true}]}) },
    T { id: "tally", name: "Tally Counter", category: "Tools", description: "Simple counters you tap up and down — for scores, reps or stock.",
        style: "minimalist", primary: "#0891B2", secondary: "#22D3EE", theme: "system", spec: || json!({
        "features": ["Counters"],
        "screens": [{"id": "Counters", "kind": "counter", "in_bottom_nav": true, "icon": "Add", "tool": {"counters": [
            {"name": "Count", "step": 1, "start": 0}, {"name": "Second count", "step": 1, "start": 0}]}},
            {"id": "Settings", "kind": "settings", "in_bottom_nav": true}]}) },
    T { id: "dice", name: "Dice & Decision", category: "Tools", description: "Roll a die or let the app decide — a randomizer, not a list.",
        style: "modern_saas", primary: "#9333EA", secondary: "#F59E0B", theme: "dark", spec: || json!({
        "features": ["Random picks"],
        "screens": [{"id": "Roll", "kind": "randomizer", "in_bottom_nav": true, "icon": "Star", "tool": {"min": 1, "max": 6}},
            {"id": "Decide", "kind": "randomizer", "in_bottom_nav": true, "icon": "Favorite", "tool": {"items": ["Yes", "No", "Maybe", "Ask again later"]}},
            {"id": "Settings", "kind": "settings", "in_bottom_nav": true}]}) },
    T { id: "tictactoe", name: "Tic-Tac-Toe", category: "Games", description: "A two-player tic-tac-toe game on a 3×3 board, with win and draw detection.",
        style: "gaming", primary: "#2563EB", secondary: "#F59E0B", theme: "dark", spec: || json!({
        "features": ["Two-player game"],
        "screens": [{"id": "Game", "kind": "tictactoe", "in_bottom_nav": true, "icon": "Star"},
            {"id": "Settings", "kind": "settings", "in_bottom_nav": true}]}) },
    T { id: "guess", name: "Guess the Number", category: "Games", description: "The app picks a secret number from 1 to 100 and gives higher/lower hints until you find it.",
        style: "gaming", primary: "#22D3EE", secondary: "#34D399", theme: "dark", spec: || json!({
        "features": ["Number guessing game"],
        "screens": [{"id": "Game", "kind": "guess", "in_bottom_nav": true, "icon": "Search", "tool": {"min": 1, "max": 100}},
            {"id": "Settings", "kind": "settings", "in_bottom_nav": true}]}) },
    T { id: "rps", name: "Rock Paper Scissors", category: "Games", description: "Play rock–paper–scissors against the device and keep a running score.",
        style: "gaming", primary: "#DB2777", secondary: "#F472B6", theme: "dark", spec: || json!({
        "features": ["Game vs. device", "Score tracking"],
        "screens": [{"id": "Play", "kind": "rps", "in_bottom_nav": true, "icon": "Favorite"},
            {"id": "Settings", "kind": "settings", "in_bottom_nav": true}]}) },
    T { id: "securenotes", name: "Secure Notes", category: "Notes", description: "Private notes behind an app lock, encrypted on the device. Shows the security features.",
        style: "minimalist", primary: "#334155", secondary: "#0EA5E9", theme: "system", spec: || json!({
        "features": ["Private notes", "App lock", "Encrypted storage"],
        "entities": [{"name": "SecureNote", "fields": [f("title", "String", true), c("category", &["Personal", "Work", "Finance", "Health", "Other"]), f("body", "String", false), f("pinned", "Boolean", false)]}],
        "screens": [{"id": "Notes", "kind": "list", "entity": "SecureNote", "in_bottom_nav": true, "icon": "Lock"}, {"id": "NoteDetail", "kind": "detail", "entity": "SecureNote"},
            {"id": "NoteEdit", "kind": "form", "entity": "SecureNote"}, {"id": "Settings", "kind": "settings", "in_bottom_nav": true}]}) },
];

pub fn list() -> Vec<TemplateInfo> {
    TEMPLATES.iter().map(|t| {
        let v = (t.spec)();
        TemplateInfo {
            id: t.id, name: t.name, category: t.category, description: t.description, style: t.style, primary: t.primary,
            screens: v["screens"].as_array().map(|a| a.iter().filter_map(|s| s["id"].as_str().map(String::from)).collect()).unwrap_or_default(),
        }
    }).collect()
}

/// A template's built-in security/privacy configuration, if it ships with one.
pub fn template_tech(id: &str) -> Option<crate::android::techconfig::TechConfig> {
    match id {
        "securenotes" => Some(crate::android::techconfig::TechConfig {
            app_lock: "pin_biometric".into(), block_screenshots: true, wipe_after_failures: true, duress_pin: true,
            ..Default::default()
        }),
        _ => None,
    }
}

/// Build the spec for a template. `name`/`package` override the defaults.
pub fn spec(id: &str, name: &str, package: &str) -> Option<AppSpec> {
    spec_with(id, name, package, template_tech(id))
}

/// Template spec with a configuration from the App Configuration Studio (None = recommended).
pub fn spec_with(id: &str, name: &str, package: &str, tech: Option<crate::android::techconfig::TechConfig>) -> Option<AppSpec> {
    let t = TEMPLATES.iter().find(|t| t.id == id)?;
    let mut raw = (t.spec)();
    raw["description"] = json!(t.description);
    raw["overview"] = json!(format!("{} — created from the '{}' template.", t.description, t.name));
    let cfg = UserConfig {
        name: if name.trim().is_empty() { t.name.into() } else { name.into() },
        package: package.into(),
        description: t.description.into(),
        primary_color: t.primary.into(),
        secondary_color: t.secondary.into(),
        theme_mode: t.theme.into(),
        design_style: t.style.into(),
        tech,
        ..Default::default()
    };
    Some(normalize(&raw, &cfg, t.description).0)
}

#[cfg(test)]
mod tests {
    /// The tool templates must really become calculator/counter/timer screens, not silently fall back to custom.
    #[test]
    fn tool_templates_have_their_tool_screens() {
        for (id, kind) in [("tipcalc", "calculator"), ("bmi", "calculator"), ("converter", "calculator"), ("pomodoro", "timer"), ("tally", "counter"), ("dice", "randomizer"),
            ("tictactoe", "tictactoe"), ("guess", "guess"), ("rps", "rps")] {
            let spec = super::spec(id, "", "").unwrap();
            let has = spec.screens.iter().any(|s| s.kind == kind && s.tool.is_some());
            assert!(has, "template {id} has no {kind} screen (fell back to custom?)");
        }
        // calculator formulas really compiled to Kotlin
        let tip = super::spec("tipcalc", "", "").unwrap();
        let calc = tip.screens.iter().find(|s| s.kind == "calculator").unwrap();
        let t = calc.tool.as_ref().unwrap();
        assert_eq!(t.inputs.len(), 3);
        assert!(t.outputs.iter().all(|o| o.expression.contains("bill")));
    }

    #[test]
    fn all_templates_normalize_cleanly() {
        assert_eq!(super::list().len(), 24);
        for t in super::list() {
            let s = super::spec(t.id, "", "").unwrap();
            assert!(!s.screens.is_empty(), "{}", t.id);
            for sc in &s.screens {
                let code = crate::android::generic::baseline_screen(&s, sc);
                let r = crate::android::kotlin_check::check_screen(&s, sc, &code);
                assert!(r.problems.is_empty(), "{} {}: {:?}", t.id, sc.id, r.problems);
            }
            let _ = crate::android::scaffold::generate(&s);
        }
    }
}

