//! Visual Design Editor backend: a structured UI tree (JSON) that is translated into Jetpack Compose.
//! The tree is stored in the project at `.las/designs/<ScreenId>.json`; applying it writes
//! `ui/screens/<ScreenId>Screen.kt` and marks the screen as kind "designed".
use crate::android::generic::file_header;
use crate::android::icons::{closest_core_icon, is_core_icon};
use crate::android::scaffold::kt_string;
use crate::android::spec::{repo_property, AppSpec, Screen};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DesignNode {
    pub id: String,
    #[serde(rename = "type")]
    pub ty: String,
    #[serde(default)]
    pub props: Map<String, Value>,
    #[serde(default)]
    pub children: Vec<DesignNode>,
}

pub const COMPONENTS: &[&str] = &[
    "Column", "Row", "Card", "Text", "Button", "TextField", "Image", "Icon", "List", "BottomBar", "Dialog", "Switch", "Checkbox",
    "Chart", "Spacer", "Divider",
];

struct Ctx<'a> {
    spec: &'a AppSpec,
    state: Vec<String>,
    collects: Vec<String>,
}

fn p<'a>(n: &'a DesignNode, k: &str) -> Option<&'a Value> { n.props.get(k) }
fn ps(n: &DesignNode, k: &str, d: &str) -> String { p(n, k).and_then(|v| v.as_str()).unwrap_or(d).to_string() }
fn pn(n: &DesignNode, k: &str, d: f64) -> f64 { p(n, k).and_then(|v| v.as_f64()).unwrap_or(d) }
fn pb(n: &DesignNode, k: &str, d: bool) -> bool { p(n, k).and_then(|v| v.as_bool()).unwrap_or(d) }

fn ident(n: &DesignNode) -> String {
    let s: String = n.id.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    format!("v{}", if s.is_empty() { "x".into() } else { s })
}

fn color(c: &str) -> Option<String> {
    let c = c.trim();
    match c {
        "" | "default" => None,
        "primary" | "secondary" | "tertiary" | "error" | "onSurface" | "onSurfaceVariant" | "surface" | "background" | "primaryContainer" | "secondaryContainer" =>
            Some(format!("MaterialTheme.colorScheme.{c}")),
        _ => {
            let h = c.trim_start_matches('#');
            if h.len() == 6 && h.chars().all(|x| x.is_ascii_hexdigit()) { Some(format!("Color(0xFF{})", h.to_uppercase())) } else { None }
        }
    }
}

fn modifier(n: &DesignNode, in_row: bool) -> String {
    let mut m = String::from("Modifier");
    match ps(n, "width", "").as_str() {
        "fill" => m.push_str(".fillMaxWidth()"),
        "weight" if in_row => m.push_str(".weight(1f)"),
        _ => {}
    }
    let pad = pn(n, "padding", 0.0);
    if pad > 0.0 { m.push_str(&format!(".padding({}.dp)", pad.min(64.0) as i64)); }
    m
}

fn action(ctx: &Ctx, n: &DesignNode) -> String {
    let a = ps(n, "action", "none");
    if a == "back" { return "nav.back()".into(); }
    if let Some(r) = a.strip_prefix("navigate:") {
        if ctx.spec.screen(r).is_some() { return format!("nav.open(Routes.{r})"); }
    }
    if let Some(m) = a.strip_prefix("toast:") {
        return format!("Toast.makeText(context, {}, Toast.LENGTH_SHORT).show()", kt_string(m));
    }
    "{}".into()
}

fn align(n: &DesignNode) -> &'static str {
    match ps(n, "align", "start").as_str() { "center" => "Alignment.CenterHorizontally", "end" => "Alignment.End", _ => "Alignment.Start" }
}

fn icon_name(n: &DesignNode) -> String {
    let i = ps(n, "icon", "Star");
    if is_core_icon(&i) { i } else { closest_core_icon(&i).to_string() }
}

fn gen(ctx: &mut Ctx, n: &DesignNode, ind: usize, in_row: bool) -> String {
    let pad = " ".repeat(ind);
    if !pb(n, "visible", true) { return String::new(); }
    let kids = |ctx: &mut Ctx, row: bool| -> String { n.children.iter().map(|c| gen(ctx, c, ind + 4, row)).collect() };
    let spacing = pn(n, "spacing", 8.0).clamp(0.0, 64.0) as i64;
    match n.ty.as_str() {
        "Column" => format!("{pad}Column(modifier = {}, verticalArrangement = Arrangement.spacedBy({spacing}.dp), horizontalAlignment = {}) {{\n{}{pad}}}\n",
            modifier(n, in_row), align(n), kids(ctx, false)),
        "Row" => format!("{pad}Row(modifier = {}, horizontalArrangement = Arrangement.spacedBy({spacing}.dp), verticalAlignment = Alignment.CenterVertically) {{\n{}{pad}}}\n",
            modifier(n, in_row), kids(ctx, true)),
        "Card" => {
            let click = match action(ctx, n).as_str() { "{}" => String::new(), a => format!(", onClick = {{ {a} }}") };
            format!("{pad}AppCard(modifier = {}{click}) {{\n{}{pad}}}\n", modifier(n, in_row), kids(ctx, false))
        }
        "Text" => {
            let style = match ps(n, "style", "body").as_str() {
                "headline" => "headlineSmall", "title" => "titleLarge", "subtitle" => "titleMedium", "label" => "labelLarge", "small" => "bodySmall", _ => "bodyLarge",
            };
            let mut extra = String::new();
            if let Some(c) = color(&ps(n, "color", "")) { extra.push_str(&format!(", color = {c}")); }
            let fs = pn(n, "fontSize", 0.0);
            if fs > 0.0 { extra.push_str(&format!(", fontSize = {}.sp", fs.clamp(8.0, 96.0) as i64)); }
            if pb(n, "bold", false) { extra.push_str(", fontWeight = FontWeight.Bold"); }
            match ps(n, "textAlign", "").as_str() { "center" => extra.push_str(", textAlign = TextAlign.Center"), "end" => extra.push_str(", textAlign = TextAlign.End"), _ => {} }
            format!("{pad}Text({}, modifier = {}, style = MaterialTheme.typography.{style}{extra})\n", kt_string(&ps(n, "text", "Text")), modifier(n, in_row))
        }
        "Button" => {
            let icon = if p(n, "icon").is_some() { format!(", icon = Icons.Filled.{}", icon_name(n)) } else { String::new() };
            format!("{pad}AppButton(text = {}, onClick = {{ {} }}, modifier = {}{icon})\n", kt_string(&ps(n, "text", "Button")), action(ctx, n), modifier(n, in_row))
        }
        "TextField" => {
            let v = ident(n);
            ctx.state.push(format!("    var {v} by remember {{ mutableStateOf({}) }}\n", kt_string(&ps(n, "value", ""))));
            let pw = if pb(n, "password", false) { ", visualTransformation = PasswordVisualTransformation()" } else { "" };
            format!("{pad}OutlinedTextField(value = {v}, onValueChange = {{ {v} = it }}, label = {{ Text({}) }}, singleLine = true, modifier = {}.fillMaxWidth(){pw})\n",
                kt_string(&ps(n, "label", "Input")), modifier(n, in_row))
        }
        "Image" | "Icon" => {
            let size = pn(n, "size", if n.ty == "Image" { 96.0 } else { 24.0 }).clamp(12.0, 320.0) as i64;
            let tint = color(&ps(n, "color", "primary")).unwrap_or_else(|| "MaterialTheme.colorScheme.primary".into());
            if n.ty == "Image" {
                let r = pn(n, "cornerRadius", 16.0).clamp(0.0, 160.0) as i64;
                format!("{pad}Box(modifier = {}.size({size}.dp).clip(RoundedCornerShape({r}.dp)).background(MaterialTheme.colorScheme.primaryContainer), contentAlignment = Alignment.Center) {{\n{pad}    Icon(Icons.Filled.{}, contentDescription = {}, tint = {tint}, modifier = Modifier.size({}.dp))\n{pad}}}\n",
                    modifier(n, in_row), icon_name(n), kt_string(&ps(n, "description", "Image")), size / 2)
            } else {
                format!("{pad}Icon(Icons.Filled.{}, contentDescription = null, tint = {tint}, modifier = {}.size({size}.dp))\n", icon_name(n), modifier(n, in_row))
            }
        }
        "Switch" | "Checkbox" => {
            let v = ident(n);
            ctx.state.push(format!("    var {v} by remember {{ mutableStateOf({}) }}\n", pb(n, "checked", false)));
            let ctl = if n.ty == "Switch" { format!("Switch(checked = {v}, onCheckedChange = {{ {v} = it }})") } else { format!("Checkbox(checked = {v}, onCheckedChange = {{ {v} = it }})") };
            if n.ty == "Switch" {
                format!("{pad}Row(modifier = {}.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {{\n{pad}    Text({}, modifier = Modifier.weight(1f))\n{pad}    {ctl}\n{pad}}}\n", modifier(n, in_row), kt_string(&ps(n, "label", "Option")))
            } else {
                format!("{pad}Row(modifier = {}, verticalAlignment = Alignment.CenterVertically) {{\n{pad}    {ctl}\n{pad}    Text({})\n{pad}}}\n", modifier(n, in_row), kt_string(&ps(n, "label", "Option")))
            }
        }
        "List" | "Chart" => {
            let ename = ps(n, "entity", "");
            let Some(e) = ctx.spec.entity(&ename).or_else(|| ctx.spec.entities.first()) else {
                return format!("{pad}Text(\"(No data model: add an entity to the app first)\")\n");
            };
            let r = repo_property(&e.name);
            let c = format!("    val {r} by AppData.{r}.items.collectAsState()\n");
            if !ctx.collects.contains(&c) { ctx.collects.push(c); }
            let title = e.fields.iter().find(|f| f.ty == "String").map(|f| f.name.clone()).unwrap_or_else(|| "id".into());
            if n.ty == "Chart" {
                format!("{pad}val days{id} = Formatters.lastDays(7)\n{pad}SimpleBarChart(\n{pad}    values = days{id}.map {{ d -> {r}.count {{ Formatters.startOfDay(it.createdAt) == d }}.toFloat() }},\n{pad}    labels = days{id}.map {{ Formatters.shortDay(it) }},\n{pad}    modifier = {},\n{pad})\n",
                    modifier(n, in_row), id = ident(n))
            } else {
                let max = pn(n, "max", 10.0).clamp(1.0, 200.0) as i64;
                let open = ctx.spec.screen_for("form", &e.name).map(|s| format!(", onClick = {{ nav.open(Routes.{}, row.id) }}", s.id)).unwrap_or_default();
                format!("{pad}{r}.sortedByDescending {{ it.createdAt }}.take({max}).forEach {{ row ->\n{pad}    AppCard({open}) {{ Text(row.{title}.toString(), style = MaterialTheme.typography.titleMedium) }}\n{pad}}}\n{pad}if ({r}.isEmpty()) Text(\"No items yet\", color = MaterialTheme.colorScheme.onSurfaceVariant)\n")
            }
        }
        "BottomBar" => {
            let mut items = String::new();
            for s in ctx.spec.screens.iter().filter(|s| s.in_bottom_nav).take(5) {
                items.push_str(&format!("{pad}    NavigationBarItem(selected = false, onClick = {{ nav.openTop(Routes.{}) }}, icon = {{ Icon(Icons.Filled.{}, contentDescription = null) }}, label = {{ Text({}) }})\n", s.id, s.icon, kt_string(&s.title)));
            }
            format!("{pad}NavigationBar {{\n{items}{pad}}}\n")
        }
        "Dialog" => {
            let v = ident(n);
            ctx.state.push(format!("    var {v} by remember {{ mutableStateOf(false) }}\n"));
            format!("{pad}AppButton(text = {}, onClick = {{ {v} = true }}, modifier = {})\n{pad}if ({v}) {{\n{pad}    AlertDialog(\n{pad}        onDismissRequest = {{ {v} = false }},\n{pad}        title = {{ Text({}) }},\n{pad}        text = {{ Text({}) }},\n{pad}        confirmButton = {{ TextButton(onClick = {{ {v} = false }}) {{ Text(\"OK\") }} }},\n{pad}    )\n{pad}}}\n",
                kt_string(&ps(n, "text", "Open")), modifier(n, in_row), kt_string(&ps(n, "title", "Title")), kt_string(&ps(n, "message", "Message")))
        }
        "Spacer" => format!("{pad}Spacer(Modifier.height({}.dp))\n", pn(n, "height", 16.0).clamp(0.0, 200.0) as i64),
        "Divider" => format!("{pad}HorizontalDivider()\n"),
        other => format!("{pad}// unknown component {other}\n"),
    }
}

/// Generate the Kotlin file for a designed screen.
pub fn to_compose(spec: &AppSpec, screen: &Screen, root: &DesignNode) -> String {
    let mut ctx = Ctx { spec, state: vec![], collects: vec![] };
    let body = gen(&mut ctx, root, 12, false);
    let mut o = file_header(spec);
    o.push_str(&format!("/** Designed with the visual editor (.las/designs/{}.json). Changes in the editor overwrite this file. */\n", screen.id));
    o.push_str(&format!("@OptIn(ExperimentalMaterial3Api::class)\n@Composable\nfun {}Screen(nav: AppNavigator, itemId: Long = -1L) {{\n    val context = LocalContext.current\n", screen.id));
    for c in &ctx.collects { o.push_str(c); }
    for s in &ctx.state { o.push_str(s); }
    o.push_str(&format!("    AppScreen(title = {}, nav = nav, showBack = {}) {{ padding ->\n", kt_string(&screen.title), if screen.in_bottom_nav { "false" } else { "nav.canGoBack()" }));
    o.push_str("        Column(\n            modifier = Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState()).padding(AppTokens.Spacing),\n        ) {\n");
    o.push_str(&body);
    o.push_str("        }\n    }\n}\n");
    o
}

/// A starting tree for a screen that has no design yet.
pub fn default_tree(screen: &Screen) -> DesignNode {
    serde_json::from_value(serde_json::json!({
        "id": "root", "type": "Column", "props": {"spacing": 12},
        "children": [
            {"id": "t1", "type": "Text", "props": {"text": screen.title, "style": "headline"}},
            {"id": "t2", "type": "Text", "props": {"text": if screen.description.is_empty() { "Describe this screen" } else { &screen.description }, "color": "onSurfaceVariant"}},
            {"id": "c1", "type": "Card", "props": {}, "children": [
                {"id": "t3", "type": "Text", "props": {"text": "Card title", "style": "subtitle"}},
                {"id": "b1", "type": "Button", "props": {"text": "Action", "width": "fill", "action": "toast:Hello"}}
            ]}
        ]
    })).unwrap()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn designs_compile_shape() {
        let spec = crate::android::templates::spec("todo", "", "").unwrap();
        let sc = spec.screens[0].clone();
        let mut tree = default_tree(&sc);
        tree.children.push(serde_json::from_value(serde_json::json!({"id": "l", "type": "List", "props": {"entity": "Task"}})).unwrap());
        tree.children.push(serde_json::from_value(serde_json::json!({"id": "s", "type": "Switch", "props": {"label": "On"}})).unwrap());
        tree.children.push(serde_json::from_value(serde_json::json!({"id": "d", "type": "Dialog", "props": {}})).unwrap());
        tree.children.push(serde_json::from_value(serde_json::json!({"id": "ch", "type": "Chart", "props": {}})).unwrap());
        let code = to_compose(&spec, &sc, &tree);
        assert!(code.contains(&format!("fun {}Screen(nav: AppNavigator, itemId: Long = -1L)", sc.id)));
        assert_eq!(crate::android::kotlin_check::brace_balance(&code), (0, 0));
        let r = crate::android::kotlin_check::check_screen(&spec, &sc, &code);
        assert!(r.problems.is_empty(), "{:?}", r.problems);
    }
}
