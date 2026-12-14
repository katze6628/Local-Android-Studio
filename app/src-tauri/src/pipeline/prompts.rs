//! Prompts for every AI stage. They are deliberately explicit and example-driven, because local models
//! (7B–30B) follow concrete contracts far better than open-ended instructions.
use crate::android::design::STYLES;
use crate::android::icons::CORE_ICONS;
use crate::android::spec::AppSpec;

pub const ANALYSIS_SYSTEM: &str = r#"You are a senior Android product analyst. Analyse the user's request for a native Android app.
Answer with ONE JSON object and nothing else, using exactly these keys:
{
  "purpose": "one sentence",
  "app_name": "short name for the app",
  "features": [{"name": "...", "description": "..."}],
  "screens": [{"name": "...", "purpose": "..."}],
  "navigation": "how the user moves between screens",
  "data": [{"entity": "SingularName", "fields": [{"name": "camelCase", "type": "String|Int|Long|Double|Boolean|Date|Choice|Relation"}]}],
  "interactions": ["..."],
  "permissions": ["INTERNET", ...],
  "dependencies": ["only if really needed"],
  "external_integrations": ["online services the app would need, e.g. a weather API; empty if none"],
  "questions": []
}
Rules:
- Put a question in "questions" ONLY when essential information is missing and no sensible default exists (max 2, short, simple). Otherwise use sensible defaults and leave it empty.
- Data must be stored locally on the device unless the user explicitly wants an online service.
- Prefer few, well-designed screens over many thin ones.
"#;

pub fn spec_system() -> String {
    format!(r##"You are a senior Android architect. Turn the analysis into a precise application specification for a Kotlin + Jetpack Compose + Material 3 app.
Answer with ONE JSON object and nothing else:
{{
  "name": "App name",
  "package": "com.example.appname (lowercase, dots)",
  "description": "one or two sentences",
  "overview": "short paragraph: what the app does and for whom",
  "theme_mode": "dark|light|system",
  "primary_color": "#RRGGBB",
  "secondary_color": "#RRGGBB",
  "background_color": "#RRGGBB only when the user asks for a specific background color, otherwise omit",
  "icon_glyph": "one of: check, star, home, heart, chart, music, chat, bolt, note, cart, sun, calendar, grid, dice",
  "features": [{{"name": "...", "description": "...", "screens": ["ScreenId", ...]}}],
  "entities": [{{"name": "PascalCaseSingular", "fields": [{{"name": "camelCase", "type": "String|Int|Long|Double|Boolean|Date|Choice|Relation", "required": true, "options": ["only for Choice"], "target": "EntityName, only for Relation"}}]}}],
  "screens": [{{"id": "PascalCase", "title": "Shown title", "kind": "KIND", "entity": "EntityName or null", "in_bottom_nav": true, "icon": "ICON", "description": "what the user sees and can do", "layout": "concrete layout: sections, cards, lists, buttons"}}],
  "start_screen": "ScreenId",
  "permissions": ["INTERNET", ...],
  "external_integrations": []
}}
KIND is one of:
- dashboard: overview with statistics and recent items
- list: searchable list of one entity (with delete, filter); needs "entity"
- form: add/edit one item of an entity (receives the item id); needs "entity"
- detail: read-only view of one item; needs "entity"
- stats: statistics and charts
- settings: theme, preferences, data management, account
- login / register: local accounts (only when the user asks for accounts, registration or login)
- calculator: input fields and computed results (tip, BMI, loan, unit/currency conversion). Add a "tool" object:
    "tool": {{"inputs": [{{"name": "camelCase", "label": "...", "unit": "optional", "default": 0,
                         "choices": [{{"label": "miles", "value": 1609.344}}]  // optional: a dropdown of numeric values}}],
             "outputs": [{{"label": "Result", "formula": "arithmetic using input names", "unit": "optional", "decimals": 2}}]}}
    Formulas may use + - * / %, parentheses, the input names, and round/floor/ceil/abs/sqrt/min/max/pow/clamp/log/ln and iff(cond,a,b). No entity needed.
- counter: tap-up/down counters (score, reps, tally). "tool": {{"counters": [{{"name": "Score", "step": 1, "start": 0}}]}}. No entity.
- timer: a countdown or stopwatch. "tool": {{"duration_seconds": 1500}} (0 = stopwatch counting up). No entity.
- randomizer: pick a random item or number (dice, coin flip, decision maker, lucky number). "tool": {{"items": ["Heads", "Tails"]}} to pick from a list, or {{"min": 1, "max": 6}} for a number. No entity.
- tictactoe: a two-player tic-tac-toe game on a 3x3 board, with win/draw detection. No "tool", no entity.
- guess: a "guess the number" game; the app picks a secret number and gives higher/lower hints. "tool": {{"min": 1, "max": 100}}. No entity.
- rps: rock-paper-scissors against the device, with a running score. No "tool", no entity.
- custom: anything else that does not fit the kinds above (a drawing pad, a free layout)
ICON is one of: {icons}
CHOOSE THE RIGHT SHAPE. Not every app is a list of records. A tip/BMI/loan/conversion app is a `calculator`
(no entities). A stopwatch/pomodoro is a `timer`. A tally/score app is a `counter`. A dice/coin/decision app is a `randomizer`. A simple game may be `tictactoe`, `guess` or `rps`. Only use entities + list/form
when the app is really about storing and browsing records (notes, tasks, expenses, contacts). Prefer the specific
kind over `custom`, and `custom` over forcing an unrelated CRUD list.
Rules:
- Every entity needs a list screen and a form screen. Fields id and createdAt exist automatically: do not add them.
- An app may have NO entities at all when it is a calculator, counter or timer.
- 2 to 5 top-level screens get "in_bottom_nav": true. Forms, details, login and register never do.
- Use Date for dates and times, Boolean for done/completed flags, Double for money and measurements.
- Use Choice with 2-8 "options" for a fixed list such as category, priority or status.
- Use Relation with "target" when one item belongs to another entity (an expense belongs to a category, a time entry to a project). Only point to entities you define.
- Never invent online backends: store everything locally. List needed online services in external_integrations.
- Respect every explicit wish of the user (screens, colors, theme, names).
"##, icons = CORE_ICONS.join(", "))
}

pub fn spec_user(prompt: &str, analysis: &str, user_choices: &str) -> String {
    format!("USER REQUEST:\n{prompt}\n\nANALYSIS:\n{analysis}\n\nCHOICES THE USER MADE (these always win):\n{user_choices}\n\nWrite the specification JSON now.")
}

pub fn style_description(style: &str) -> String {
    STYLES.iter().find(|s| s.0 == style).map(|s| format!("{}: {}", s.1, s.2)).unwrap_or_else(|| style.to_string())
}

pub const SCREEN_SYSTEM: &str = r#"You are an expert Android developer writing Kotlin with Jetpack Compose and Material 3.
You write ONE screen file of an existing, generated project. Follow these rules exactly:
1. Output the complete file body inside one ```kotlin code block. Do NOT write the package line or any import lines: all needed imports are added automatically (Compose foundation/layout/lazy/material3/runtime/ui, Icons.Filled.*, and the project's data, navigation, components, theme and util packages).
2. The file must define exactly: @Composable fun <Id>Screen(nav: AppNavigator, itemId: Long = -1L)
3. Use ONLY the project API described in the CONTRACT (AppData repositories, Routes, nav, AppScreen, AppCard, …). Do not redefine those classes.
4. Use ONLY Jetpack Compose, Material 3 and the Kotlin/Android standard library. No other libraries (no Coil, Hilt, Room, Retrofit, ViewModel libraries).
5. Wrap the screen in AppScreen(title = ..., nav = nav, showBack = ...) { padding -> ... } and apply Modifier.padding(padding) to the content.
6. Read data with: val items by AppData.<repo>.items.collectAsState(). Write with add/update/upsert/delete. Data is persisted automatically.
7. Icons: only Icons.Filled.<Name> with names from the CONTRACT list.
8. Implement every described feature completely. No TODOs, no placeholders, no fake data, no empty click handlers.
9. Use AppTokens.Spacing / AppTokens.CornerRadius and MaterialTheme colors so the design stays consistent.
10. Small helper composables are allowed in the file but must be private and named differently from the shared components.
"#;

pub fn screen_user(spec: &AppSpec, screen_id: &str, contract: &str, baseline: &str) -> String {
    let s = spec.screen(screen_id).unwrap();
    let feats: Vec<String> = spec.features.iter().filter(|f| f.screens.iter().any(|x| x == screen_id) || f.screens.is_empty())
        .map(|f| format!("- {}: {}", f.name, f.description)).collect();
    let others: Vec<String> = spec.screens.iter().filter(|x| x.id != screen_id).map(|x| format!("- Routes.{} ({}, {}): {}", x.id, x.kind, x.title, x.description)).collect();
    format!(
"APP: {name} — {desc}
DESIGN STYLE: {style}. Theme: {theme}. Primary color {p}, secondary {sec}.

SCREEN TO WRITE: {id}Screen
Title: {title}
Kind: {kind}{entity}
Description: {sdesc}
Layout: {layout}

FEATURES OF THIS APP:
{feats}

OTHER SCREENS:
{others}

CONTRACT:
{contract}

BASELINE: this implementation already compiles and works. Improve and extend it so that it fully implements the description and layout above and looks great in the {style} style. Keep the function signature, keep everything that already works, and keep using the same project API.
```kotlin
{baseline}
```
Write the complete improved file body now (no package, no imports).",
        name = spec.name, desc = spec.description, style = style_description(&spec.design.style), theme = spec.theme_mode,
        p = spec.primary_color, sec = spec.secondary_color, id = s.id, title = s.title, kind = s.kind,
        entity = s.entity.as_ref().map(|e| format!("\nEntity: {e}")).unwrap_or_default(),
        sdesc = if s.description.is_empty() { "(see title and features)" } else { &s.description },
        layout = if s.layout.is_empty() { "(choose a clear, modern layout)" } else { &s.layout },
        feats = if feats.is_empty() { "(none listed)".into() } else { feats.join("\n") }, others = others.join("\n"),
        contract = contract, baseline = strip_header(baseline))
}

/// Remove package and import lines (the model is told not to write them).
pub fn strip_header(code: &str) -> String {
    code.lines().filter(|l| !l.trim_start().starts_with("package ") && !l.trim_start().starts_with("import ")).collect::<Vec<_>>().join("\n").trim().to_string()
}

pub const FIX_SYSTEM: &str = r#"You are an expert Kotlin/Jetpack Compose developer fixing compilation errors in one file of an Android project.
Return the COMPLETE corrected file body in one ```kotlin code block, without package and import lines (they are added automatically).
Fix the root cause of every listed error. Keep the function signature <Id>Screen(nav: AppNavigator, itemId: Long = -1L) and all working functionality.
Use only the API in the CONTRACT, Jetpack Compose, Material 3 and the Kotlin standard library. Icons only Icons.Filled.<Name> from the allowed list.
Common causes: a name that does not exist in the CONTRACT, a wrong parameter name, a missing `by` delegate (use `val x by flow.collectAsState()`), a Long/Int mix-up, calling a @Composable function from a non-composable lambda like onClick, or an unknown icon."#;

pub fn fix_user(path: &str, errors: &str, code: &str, contract: &str) -> String {
    let numbered: String = code.lines().enumerate().map(|(i, l)| format!("{:>4} | {l}\n", i + 1)).collect();
    format!("FILE: {path}\n\nCOMPILER ERRORS (line numbers refer to the full file below):\n{errors}\n\nFULL FILE:\n{numbered}\nCONTRACT:\n{contract}\n\nReturn the corrected file body now (no package, no imports).")
}

pub const EDIT_PLAN_SYSTEM: &str = r##"You are the AI assistant inside an Android app generator. The user asks for a change to an existing app.
You receive the current specification (JSON) and the list of screens. Plan the change.
Answer with ONE JSON object and nothing else:
{
  "summary": "what you will change, in one or two sentences, in the user's language",
  "spec": { ...the COMPLETE updated specification, same format... } or null when the specification does not change,
  "modify": [{"screen": "ExistingScreenId", "instructions": "precise instructions for this screen"}],
  "answer": "if the user only asked a question, the answer; otherwise empty"
}
Rules:
- Colors, theme, app name, design, new or removed screens, new or changed data fields and permissions are changes to "spec".
  The background color is spec.background_color ("#RRGGBB"); primary/secondary colors are spec.primary_color / spec.secondary_color.
- Placing or adding buttons, texts or sections on a screen is a "modify" instruction for that screen (e.g. "add an IconButton with Icons.Filled.Settings in the AppScreen actions (top right) that opens Routes.Settings").
- A new screen is added to spec.screens (it is then written automatically); do not also list it in "modify".
- List an existing screen in "modify" only if its code must change. Keep screen ids stable.
- Never remove screens, entities or fields unless the user asks for it."##;

pub fn edit_screen_user(spec: &AppSpec, screen_id: &str, contract: &str, current: &str, instructions: &str, request: &str) -> String {
    let s = spec.screen(screen_id).unwrap();
    format!(
"APP: {} — design style {}.
USER REQUEST: {request}
CHANGE FOR THIS SCREEN ({}Screen, kind {}): {instructions}

CONTRACT:
{contract}

CURRENT FILE BODY:
```kotlin
{}
```
Return the complete updated file body (no package, no imports). Change only what is needed; keep all other behaviour.",
        spec.name, style_description(&spec.design.style), s.id, s.kind, strip_header(current))
}
