//! Baseline screens, generated deterministically from the spec.
//!
//! They serve three purposes:
//! 1. Templates: the template library builds complete, working apps from them without any AI.
//! 2. Starting point: the AI receives the baseline of a screen and improves/extends it, which is far more
//!    reliable for small local models than writing a screen from nothing.
//! 3. Safety net: if the AI version of a screen still does not compile after the allowed fix attempts,
//!    the baseline is restored and this is reported to the user (never hidden).
use crate::android::scaffold::kt_string;
use crate::android::spec::{humanize, repo_property, AppSpec, Entity, Field, Screen};

/// Imports every screen file gets. The AI is told not to write imports; this header is added instead.
pub fn standard_imports(pkg: &str) -> String {
    format!(
        "import android.widget.Toast
import androidx.compose.foundation.*
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.*
import androidx.compose.foundation.shape.*
import androidx.compose.foundation.text.*
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.*
import androidx.compose.ui.draw.*
import androidx.compose.ui.graphics.*
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.*
import androidx.compose.ui.text.style.*
import androidx.compose.ui.unit.*
import {pkg}.data.*
import {pkg}.navigation.*
import {pkg}.ui.components.*
import {pkg}.ui.theme.*
import {pkg}.util.*
")
}

pub fn file_header(spec: &AppSpec) -> String {
    let mvvm = if spec.tech.architecture == "mvvm" {
        format!("import androidx.lifecycle.viewmodel.compose.viewModel\nimport {}.ui.viewmodel.*\n", spec.package)
    } else { String::new() };
    // Apps without entities have no data.model package; importing it would not resolve.
    let model = if spec.entities.is_empty() { String::new() } else { format!("import {}.data.model.*\n", spec.package) };
    format!("package {}.ui.screens\n\n{}{model}{mvvm}\n", spec.package, standard_imports(&spec.package))
}

/// MVVM: entity screens get their ViewModel and use it instead of the repository; list state moves into it.
fn apply_mvvm(spec: &AppSpec, s: &Screen, body: String) -> String {
    if spec.tech.architecture != "mvvm" || !matches!(s.kind.as_str(), "list" | "form" | "detail") { return body; }
    let Some(e) = entity_of(spec, s) else { return body };
    let repo = repo_property(&e.name);
    let sig = signature(s);
    let Some(rest) = body.strip_prefix(&sig) else { return body };
    let mut rest = rest.replace(&format!("AppData.{repo}."), "vm.");
    for (var, init) in [("query", "\"\""), ("filter", "\"All\""), ("choice", "\"All\""), ("sort", "\"Newest\"")] {
        rest = rest.replace(&format!("var {var} by remember {{ mutableStateOf({init}) }}"), &format!("var {var} by vm::{var}"));
    }
    format!("{sig}    val vm: {}ViewModel = viewModel()\n{rest}", e.name)
}

fn title_field(e: &Entity) -> &Field {
    e.fields.iter().find(|f| f.ty == "String").unwrap_or(&e.fields[0])
}

fn bool_field(e: &Entity) -> Option<&Field> {
    e.fields.iter().find(|f| f.ty == "Boolean")
}

fn choice_field(e: &Entity) -> Option<&Field> {
    e.fields.iter().find(|f| f.ty == "Choice")
}

fn kt_list(items: &[String]) -> String {
    format!("listOf({})", items.iter().map(|x| kt_string(x)).collect::<Vec<_>>().join(", "))
}

/// Kotlin expression with the display name of the item a relation field points to.
fn relation_name(spec: &AppSpec, f: &Field, var: &str) -> String {
    relation_name_or(spec, f, var, "—")
}

fn relation_name_or(spec: &AppSpec, f: &Field, var: &str, fallback: &str) -> String {
    let Some(t) = f.target.as_deref().and_then(|t| spec.entity(t)) else { return format!("{var}.{}.toString()", f.name) };
    format!("(AppData.{}.get({var}.{})?.{}?.ifBlank {{ null }} ?: {})", repo_property(&t.name), f.name, title_field(t).name, kt_string(fallback))
}

/// Sort options offered in a list: label and the Kotlin sort call on `list`.
fn sort_options(e: &Entity) -> Vec<(String, String)> {
    let mut v = vec![
        ("Newest".to_string(), "sortedByDescending { it.createdAt }".to_string()),
        ("Oldest".to_string(), "sortedBy { it.createdAt }".to_string()),
        ("A–Z".to_string(), format!("sortedBy {{ it.{}.lowercase() }}", title_field(e).name)),
    ];
    if let Some(d) = e.fields.iter().find(|f| f.ty == "Date") {
        v.push((d.label.clone(), format!("sortedBy {{ it.{} }}", d.name)));
    }
    if let Some(n) = e.fields.iter().find(|f| matches!(f.ty.as_str(), "Int" | "Long" | "Double")) {
        v.push((format!("{} (high–low)", n.label), format!("sortedByDescending {{ it.{} }}", n.name)));
    }
    if let Some(c) = choice_field(e) {
        v.push((c.label.clone(), format!("sortedBy {{ {}.indexOf(it.{}) }}", kt_list(&c.options), c.name)));
    }
    let mut seen = std::collections::HashSet::new();
    v.retain(|(l, _)| seen.insert(l.to_lowercase()));
    v
}

fn subtitle_expr(spec: &AppSpec, e: &Entity, var: &str) -> String {
    let base = subtitle_base(e, var);
    let mut parts: Vec<String> = vec![];
    if let Some(c) = choice_field(e) { parts.push(format!("{var}.{}", c.name)); }
    if let Some(r) = e.fields.iter().find(|f| f.ty == "Relation" && f.target.as_deref().and_then(|t| spec.entity(t)).is_some()) {
        parts.push(relation_name_or(spec, r, var, ""));
    }
    if parts.is_empty() { return base; }
    parts.push(base);
    format!("listOf({}).filter {{ it.isNotBlank() }}.joinToString(\" · \")", parts.join(", "))
}

fn subtitle_base(e: &Entity, var: &str) -> String {
    let title = &title_field(e).name;
    if let Some(d) = e.fields.iter().find(|f| f.ty == "Date") {
        return format!("Formatters.date({var}.{})", d.name);
    }
    if let Some(s) = e.fields.iter().find(|f| f.ty == "String" && &f.name != title) {
        return format!("{var}.{}", s.name);
    }
    if let Some(n) = e.fields.iter().find(|f| matches!(f.ty.as_str(), "Int" | "Long" | "Double")) {
        let v = if n.ty == "Double" { format!("Formatters.number({var}.{})", n.name) } else { format!("{var}.{}.toString()", n.name) };
        return format!("{} + \": \" + {v}", kt_string(&n.label));
    }
    format!("Formatters.date({var}.createdAt)")
}

pub fn baseline_screen(spec: &AppSpec, s: &Screen) -> String {
    let body = match s.kind.as_str() {
        "list" => list(spec, s),
        "form" => form(spec, s),
        "detail" => detail(spec, s),
        "dashboard" => dashboard(spec, s),
        "stats" => stats(spec, s),
        "settings" => settings(spec, s),
        "login" => login(spec, s),
        "register" => register(spec, s),
        "calculator" => calculator(spec, s),
        "counter" => counter(spec, s),
        "timer" => timer(spec, s),
        "randomizer" => randomizer(spec, s),
        "tictactoe" => tictactoe(spec, s),
        "guess" => guess(spec, s),
        "rps" => rps(spec, s),
        _ => custom(spec, s),
    };
    format!("{}{}", file_header(spec), apply_mvvm(spec, s, body))
}

fn entity_of<'a>(spec: &'a AppSpec, s: &Screen) -> Option<&'a Entity> {
    s.entity.as_deref().and_then(|e| spec.entity(e)).or_else(|| spec.entities.first())
}

fn signature(s: &Screen) -> String {
    format!("@OptIn(ExperimentalMaterial3Api::class)\n@Composable\nfun {}Screen(nav: AppNavigator, itemId: Long = -1L) {{\n", s.id)
}

fn back_expr(s: &Screen) -> &'static str {
    if s.in_bottom_nav { "false" } else { "nav.canGoBack()" }
}

fn list(spec: &AppSpec, s: &Screen) -> String {
    let Some(e) = entity_of(spec, s) else { return custom(spec, s) };
    let repo = repo_property(&e.name);
    let title = &title_field(e).name;
    let form_route = spec.screen_for("form", &e.name).map(|f| format!("Routes.{}", f.id));
    let detail_route = spec.screen_for("detail", &e.name).map(|f| format!("Routes.{}", f.id));
    let open_route = detail_route.clone().or(form_route.clone());
    let search: Vec<String> = e.fields.iter().filter(|f| f.ty == "String" || f.ty == "Choice").map(|f| format!("it.{}.contains(query, ignoreCase = true)", f.name)).collect();
    let b = bool_field(e);
    let c = choice_field(e);
    let sorts = sort_options(e);
    let mut o = signature(s);
    o.push_str(&format!("    val items by AppData.{repo}.items.collectAsState()\n"));
    o.push_str("    var query by remember { mutableStateOf(\"\") }\n");
    if b.is_some() { o.push_str("    var filter by remember { mutableStateOf(\"All\") }\n"); }
    if c.is_some() { o.push_str("    var choice by remember { mutableStateOf(\"All\") }\n"); }
    o.push_str("    var sort by remember { mutableStateOf(\"Newest\") }\n");
    o.push_str(&format!("    var toDelete by remember {{ mutableStateOf<{}?>(null) }}\n", e.name));
    o.push_str("    val visible = items\n");
    o.push_str(&format!("        .filter {{ query.isBlank() || {} }}\n", if search.is_empty() { "true".into() } else { search.join(" || ") }));
    if let Some(b) = b {
        o.push_str(&format!("        .filter {{ when (filter) {{ \"Open\" -> !it.{0}; \"Done\" -> it.{0}; else -> true }} }}\n", b.name));
    }
    if let Some(c) = c {
        o.push_str(&format!("        .filter {{ choice == \"All\" || it.{} == choice }}\n", c.name));
    }
    o.push_str("        .let { list ->\n            when (sort) {\n");
    for (label, call) in sorts.iter().skip(1) {
        o.push_str(&format!("                {} -> list.{call}\n", kt_string(label)));
    }
    o.push_str(&format!("                else -> list.{}\n            }}\n        }}\n\n", sorts[0].1));
    o.push_str(&format!("    AppScreen(\n        title = {},\n        nav = nav,\n        showBack = {},\n", kt_string(&s.title), back_expr(s)));
    if let Some(f) = &form_route {
        o.push_str(&format!("        floatingActionButton = {{\n            FloatingActionButton(onClick = {{ nav.open({f}) }}) {{\n                Icon(Icons.Filled.Add, contentDescription = \"Add\")\n            }}\n        }},\n"));
    }
    o.push_str("    ) { padding ->\n");
    o.push_str("        Column(modifier = Modifier.fillMaxSize().padding(padding).padding(horizontal = AppTokens.Spacing)) {\n");
    o.push_str("            SearchField(value = query, onValueChange = { query = it }, placeholder = \"Search\")\n");
    o.push_str("            Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {\n");
    if b.is_some() {
        o.push_str("                Row(modifier = Modifier.weight(1f).horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(AppTokens.SpacingSmall)) {\n                    listOf(\"All\", \"Open\", \"Done\").forEach { f ->\n                        FilterChip(selected = filter == f, onClick = { filter = f }, label = { Text(f) })\n                    }\n                }\n");
    } else {
        o.push_str("                Spacer(Modifier.weight(1f))\n");
    }
    let labels: Vec<String> = sorts.iter().map(|(l, _)| l.clone()).collect();
    o.push_str(&format!("                SortMenu(options = {}, selected = sort, onSelect = {{ sort = it }})\n            }}\n", kt_list(&labels)));
    if let Some(c) = c {
        let mut opts = vec!["All".to_string()];
        opts.extend(c.options.iter().filter(|x| x.as_str() != "All").cloned());
        o.push_str(&format!("            ChoiceChips(label = \"\", options = {}, selected = choice, onSelect = {{ choice = it }})\n", kt_list(&opts)));
    }
    o.push_str(&format!("            if (visible.isEmpty()) {{\n                EmptyState(\n                    title = if (items.isEmpty()) \"Nothing here yet\" else \"No matches\",\n                    message = if (items.isEmpty()) \"{}\" else \"Try another search or filter.\",\n                    icon = Icons.Filled.{},\n                )\n            }} else {{\n",
        if form_route.is_some() { "Tap + to add the first one." } else { "Items you add will appear here." }, s.icon));
    o.push_str("                LazyColumn(\n                    verticalArrangement = Arrangement.spacedBy(AppTokens.SpacingSmall),\n                    contentPadding = PaddingValues(top = AppTokens.SpacingSmall, bottom = 96.dp),\n                ) {\n");
    o.push_str("                    items(visible, key = { it.id }) { item ->\n");
    let click = open_route.as_ref().map(|r| format!("onClick = {{ nav.open({r}, item.id) }}")).unwrap_or_default();
    o.push_str(&format!("                        AppCard({click}) {{\n                            Row(verticalAlignment = Alignment.CenterVertically) {{\n"));
    if let Some(b) = b {
        o.push_str(&format!("                                Checkbox(checked = item.{0}, onCheckedChange = {{ AppData.{repo}.update(item.copy({0} = it)) }})\n", b.name));
    }
    let deco = b.map(|b| format!(",\n                                        textDecoration = if (item.{}) TextDecoration.LineThrough else null", b.name)).unwrap_or_default();
    o.push_str(&format!("                                Column(modifier = Modifier.weight(1f)) {{\n                                    Text(\n                                        item.{title}.ifBlank {{ \"(untitled)\" }},\n                                        style = MaterialTheme.typography.titleMedium,\n                                        maxLines = 2,\n                                        overflow = TextOverflow.Ellipsis{deco},\n                                    )\n"));
    o.push_str(&format!("                                    Text(\n                                        {},\n                                        style = MaterialTheme.typography.bodyMedium,\n                                        color = MaterialTheme.colorScheme.onSurfaceVariant,\n                                        maxLines = 1,\n                                        overflow = TextOverflow.Ellipsis,\n                                    )\n                                }}\n", subtitle_expr(spec, e, "item")));
    o.push_str("                                IconButton(onClick = { toDelete = item }) {\n                                    Icon(Icons.Filled.Delete, contentDescription = \"Delete\")\n                                }\n");
    o.push_str("                            }\n                        }\n                    }\n                }\n            }\n        }\n    }\n\n");
    o.push_str(&format!("    toDelete?.let {{ item ->\n        ConfirmDialog(\n            title = \"Delete this item?\",\n            text = \"This cannot be undone.\",\n            onConfirm = {{ AppData.{repo}.delete(item.id) }},\n            onDismiss = {{ toDelete = null }},\n        )\n    }}\n}}\n"));
    o
}

fn field_state(f: &Field) -> String {
    match f.ty.as_str() {
        "String" => format!("    var {0} by remember(itemId) {{ mutableStateOf(existing?.{0} ?: \"\") }}\n", f.name),
        "Int" | "Long" | "Double" => format!("    var {0} by remember(itemId) {{ mutableStateOf(existing?.{0}?.let {{ {1} }} ?: \"\") }}\n", f.name,
            if f.ty == "Double" { "Formatters.number(it)" } else { "it.toString()" }),
        "Boolean" => format!("    var {0} by remember(itemId) {{ mutableStateOf(existing?.{0} ?: false) }}\n", f.name),
        "Choice" => format!("    var {0} by remember(itemId) {{ mutableStateOf(existing?.{0} ?: {1}) }}\n", f.name, kt_string(f.options.first().map(|x| x.as_str()).unwrap_or(""))),
        "Relation" => format!("    var {0} by remember(itemId) {{ mutableStateOf(existing?.{0} ?: 0L) }}\n", f.name),
        _ => format!("    var {0} by remember(itemId) {{ mutableStateOf(existing?.{0} ?: System.currentTimeMillis()) }}\n", f.name),
    }
}

fn field_input(spec: &AppSpec, f: &Field) -> String {
    let label = format!("{}{}", f.label, if f.required { " *" } else { "" });
    match f.ty.as_str() {
        "Choice" => format!("            ChoiceChips(label = {1}, options = {2}, selected = {0}, onSelect = {{ {0} = it }})\n", f.name, kt_string(&label), kt_list(&f.options)),
        "Relation" => match f.target.as_deref().and_then(|t| spec.entity(t)) {
            Some(t) => format!("            val {0}Options by AppData.{1}.items.collectAsState()\n            PickerField(label = {2}, options = {0}Options.map {{ it.id to it.{3} }}, selected = {0}, onSelect = {{ {0} = it }})\n",
                f.name, repo_property(&t.name), kt_string(&label), title_field(t).name),
            None => String::new(),
        },
        "String" => {
            let multi = ["note", "description", "content", "body", "text", "comment", "message", "detail", "instruction"].iter().any(|k| f.name.to_lowercase().contains(k));
            format!("            OutlinedTextField(\n                value = {0},\n                onValueChange = {{ {0} = it }},\n                label = {{ Text({1}) }},\n                modifier = Modifier.fillMaxWidth(),\n                {2}\n                shape = RoundedCornerShape(AppTokens.CornerRadius),\n            )\n",
                f.name, kt_string(&label), if multi { "minLines = 3," } else { "singleLine = true," })
        }
        "Int" | "Long" => format!("            NumberField(value = {0}, onValueChange = {{ {0} = it }}, label = {1})\n", f.name, kt_string(&label)),
        "Double" => format!("            NumberField(value = {0}, onValueChange = {{ {0} = it }}, label = {1}, decimal = true)\n", f.name, kt_string(&label)),
        "Boolean" => format!("            Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {{\n                Text({1}, modifier = Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)\n                Switch(checked = {0}, onCheckedChange = {{ {0} = it }})\n            }}\n", f.name, kt_string(&f.label)),
        _ => format!("            OutlinedButton(onClick = {{ pickDate(context, {0}) {{ {0} = it }} }}, modifier = Modifier.fillMaxWidth()) {{\n                Icon(Icons.Filled.DateRange, contentDescription = null)\n                Spacer(Modifier.width(8.dp))\n                Text({1} + \": \" + Formatters.date({0}))\n            }}\n", f.name, kt_string(&f.label)),
    }
}

fn field_value(f: &Field) -> String {
    match f.ty.as_str() {
        "String" => format!("{} = {}.trim()", f.name, f.name),
        "Int" => format!("{0} = {0}.toIntOrNull() ?: 0", f.name),
        "Long" => format!("{0} = {0}.toLongOrNull() ?: 0L", f.name),
        "Double" => format!("{0} = {0}.replace(',', '.').toDoubleOrNull() ?: 0.0", f.name),
        _ => format!("{0} = {0}", f.name),
    }
}

fn form(spec: &AppSpec, s: &Screen) -> String {
    let Some(e) = entity_of(spec, s) else { return custom(spec, s) };
    let repo = repo_property(&e.name);
    let noun = humanize(&e.name).to_lowercase();
    let mut o = signature(s);
    o.push_str(&format!("    val existing = remember(itemId) {{ if (itemId > 0) AppData.{repo}.get(itemId) else null }}\n"));
    for f in &e.fields { o.push_str(&field_state(f)); }
    o.push_str("    var error by remember { mutableStateOf<String?>(null) }\n    var confirmDelete by remember { mutableStateOf(false) }\n    val context = LocalContext.current\n\n");
    o.push_str(&format!("    AppScreen(\n        title = if (existing == null) {} else {},\n        nav = nav,\n        showBack = true,\n", kt_string(&format!("New {noun}")), kt_string(&format!("Edit {noun}"))));
    o.push_str("        actions = {\n            if (existing != null) {\n                IconButton(onClick = { confirmDelete = true }) { Icon(Icons.Filled.Delete, contentDescription = \"Delete\") }\n            }\n        },\n    ) { padding ->\n");
    o.push_str("        Column(\n            modifier = Modifier\n                .fillMaxSize()\n                .padding(padding)\n                .verticalScroll(rememberScrollState())\n                .padding(AppTokens.Spacing),\n            verticalArrangement = Arrangement.spacedBy(AppTokens.SpacingSmall),\n        ) {\n");
    for f in &e.fields { o.push_str(&field_input(spec, f)); }
    o.push_str("            error?.let { Text(it, color = MaterialTheme.colorScheme.error) }\n            Spacer(Modifier.height(AppTokens.Spacing))\n");
    let checks: Vec<String> = e.fields.iter().filter(|f| f.required && matches!(f.ty.as_str(), "String" | "Relation"))
        .map(|f| if f.ty == "Relation" {
            format!("{} == 0L -> error = {}", f.name, kt_string(&format!("Please choose {}", f.label.to_lowercase())))
        } else {
            format!("{}.isBlank() -> error = {}", f.name, kt_string(&format!("Please fill in {}", f.label.to_lowercase())))
        }).collect();
    let values: Vec<String> = e.fields.iter().map(field_value).collect();
    o.push_str("            AppButton(\n                text = \"Save\",\n                icon = Icons.Filled.Done,\n                modifier = Modifier.fillMaxWidth(),\n                onClick = {\n                    when {\n");
    for c in &checks { o.push_str(&format!("                        {c}\n")); }
    o.push_str(&format!("                        else -> {{\n                            val item = (existing ?: {}()).copy(\n", e.name));
    for v in &values { o.push_str(&format!("                                {v},\n")); }
    o.push_str(&format!("                            )\n                            AppData.{repo}.upsert(item)\n                            Toast.makeText(context, \"Saved\", Toast.LENGTH_SHORT).show()\n                            nav.back()\n                        }}\n                    }}\n                }},\n            )\n        }}\n    }}\n\n"));
    o.push_str(&format!("    if (confirmDelete && existing != null) {{\n        ConfirmDialog(\n            title = \"Delete this {noun}?\",\n            text = \"This cannot be undone.\",\n            onConfirm = {{\n                AppData.{repo}.delete(existing.id)\n                nav.back()\n            }},\n            onDismiss = {{ confirmDelete = false }},\n        )\n    }}\n}}\n"));
    o
}

fn value_text(spec: &AppSpec, f: &Field, var: &str) -> String {
    match f.ty.as_str() {
        "Relation" => relation_name(spec, f, var),
        "Choice" => format!("{var}.{}.ifBlank {{ \"—\" }}", f.name),
        "Date" => format!("Formatters.date({var}.{})", f.name),
        "Double" => format!("Formatters.number({var}.{})", f.name),
        "Boolean" => format!("if ({var}.{}) \"Yes\" else \"No\"", f.name),
        "String" => format!("{var}.{}.ifBlank {{ \"—\" }}", f.name),
        _ => format!("{var}.{}.toString()", f.name),
    }
}

fn detail(spec: &AppSpec, s: &Screen) -> String {
    let Some(e) = entity_of(spec, s) else { return custom(spec, s) };
    let repo = repo_property(&e.name);
    let form = spec.screen_for("form", &e.name).map(|f| f.id.clone());
    let mut o = signature(s);
    o.push_str(&format!("    val items by AppData.{repo}.items.collectAsState()\n    val item = items.firstOrNull {{ it.id == itemId }}\n\n"));
    o.push_str(&format!("    AppScreen(\n        title = {},\n        nav = nav,\n        showBack = true,\n", kt_string(&s.title)));
    if let Some(f) = &form {
        o.push_str(&format!("        actions = {{\n            if (item != null) {{\n                IconButton(onClick = {{ nav.open(Routes.{f}, item.id) }}) {{ Icon(Icons.Filled.Edit, contentDescription = \"Edit\") }}\n            }}\n        }},\n"));
    }
    o.push_str("    ) { padding ->\n        if (item == null) {\n            EmptyState(title = \"Not found\", message = \"This item no longer exists.\", icon = Icons.Filled.Info, modifier = Modifier.padding(padding))\n        } else {\n");
    o.push_str("            Column(\n                modifier = Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState()).padding(AppTokens.Spacing),\n                verticalArrangement = Arrangement.spacedBy(AppTokens.SpacingSmall),\n            ) {\n                AppCard {\n");
    for f in &e.fields {
        o.push_str(&format!("                    Text({}, style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)\n                    Text({}, style = MaterialTheme.typography.bodyLarge)\n                    Spacer(Modifier.height(AppTokens.SpacingSmall))\n", kt_string(&f.label), value_text(spec, f, "item")));
    }
    o.push_str("                    Text(\"Created \" + Formatters.dateTime(item.createdAt), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)\n                }\n");
    // items of other entities that point to this one (e.g. the time entries of a project)
    for other in &spec.entities {
        for rf in other.fields.iter().filter(|f| f.ty == "Relation" && f.target.as_deref() == Some(e.name.as_str())) {
            let r = repo_property(&other.name);
            let var = format!("related{}By{}", other.name, rf.name);
            let open = spec.screen_for("detail", &other.name).or_else(|| spec.screen_for("form", &other.name)).map(|x| x.id.clone());
            let click = open.map(|id| format!("onClick = {{ nav.open(Routes.{id}, rel.id) }}")).unwrap_or_default();
            o.push_str(&format!("                val {var} = AppData.{r}.items.collectAsState().value.filter {{ it.{} == item.id }}\n", rf.name));
            o.push_str(&format!("                SectionHeader({} + \" (\" + {var}.size + \")\")\n", kt_string(&humanize(&r))));
            o.push_str(&format!("                if ({var}.isEmpty()) {{\n                    Text(\"Nothing linked yet.\", style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)\n                }}\n"));
            o.push_str(&format!("                {var}.sortedByDescending {{ it.createdAt }}.take(20).forEach {{ rel ->\n                    AppCard({click}) {{\n                        Text(rel.{}.ifBlank {{ \"(untitled)\" }}, style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)\n                        Text({}, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)\n                    }}\n                }}\n",
                title_field(other).name, subtitle_expr(spec, other, "rel")));
        }
    }
    o.push_str("            }\n        }\n    }\n}\n");
    o
}

fn dashboard(spec: &AppSpec, s: &Screen) -> String {
    let mut o = signature(s);
    for e in &spec.entities {
        let r = repo_property(&e.name);
        o.push_str(&format!("    val {r} by AppData.{r}.items.collectAsState()\n"));
    }
    let auth = spec.has_auth();
    if auth { o.push_str("    val user by AppData.auth.currentUser.collectAsState()\n"); }
    o.push_str(&format!("\n    AppScreen(title = {}, nav = nav, showBack = {}) {{ padding ->\n", kt_string(&s.title), back_expr(s)));
    o.push_str("        LazyColumn(\n            modifier = Modifier.fillMaxSize().padding(padding),\n            contentPadding = PaddingValues(AppTokens.Spacing),\n            verticalArrangement = Arrangement.spacedBy(AppTokens.Spacing),\n        ) {\n");
    let greet = if auth { "\"Hello, \" + AppData.auth.displayName(user)".to_string() } else { kt_string(&format!("Welcome to {}", spec.name)) };
    o.push_str(&format!("            item {{\n                Text({greet}, style = MaterialTheme.typography.headlineSmall)\n                Text(Formatters.date(System.currentTimeMillis()), style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)\n            }}\n"));
    if spec.entities.is_empty() {
        o.push_str(&format!("            item {{\n                AppCard {{\n                    Text({}, style = MaterialTheme.typography.bodyLarge)\n                }}\n            }}\n", kt_string(if spec.description.is_empty() { &spec.name } else { &spec.description })));
    }
    for e in &spec.entities {
        let r = repo_property(&e.name);
        let noun = humanize(&e.name);
        o.push_str("            item {\n                Row(horizontalArrangement = Arrangement.spacedBy(AppTokens.Spacing)) {\n");
        o.push_str(&format!("                    StatCard(label = {}, value = {r}.size.toString(), modifier = Modifier.weight(1f), icon = Icons.Filled.List)\n", kt_string(&format!("{noun} total"))));
        if let Some(b) = bool_field(e) {
            o.push_str(&format!("                    StatCard(label = {}, value = {r}.count {{ it.{} }}.toString(), modifier = Modifier.weight(1f), icon = Icons.Filled.CheckCircle)\n", kt_string(&b.label), b.name));
        } else {
            o.push_str(&format!("                    StatCard(label = \"Today\", value = {r}.count {{ Formatters.isToday(it.createdAt) }}.toString(), modifier = Modifier.weight(1f), icon = Icons.Filled.DateRange)\n"));
        }
        o.push_str("                }\n            }\n");
    }
    if let Some(e) = spec.entities.first() {
        let r = repo_property(&e.name);
        o.push_str(&format!("            item {{\n                AppCard {{\n                    Text(\"Last 7 days\", style = MaterialTheme.typography.titleMedium)\n                    Spacer(Modifier.height(AppTokens.SpacingSmall))\n                    val days = Formatters.lastDays(7)\n                    SimpleBarChart(\n                        values = days.map {{ d -> {r}.count {{ Formatters.startOfDay(it.createdAt) == d }}.toFloat() }},\n                        labels = days.map {{ Formatters.shortDay(it) }},\n                    )\n                }}\n            }}\n"));
        let open = spec.screen_for("detail", &e.name).or_else(|| spec.screen_for("form", &e.name)).map(|x| x.id.clone());
        let title = &title_field(e).name;
        o.push_str(&format!("            item {{ SectionHeader(\"Recent\") }}\n            val recent = {r}.sortedByDescending {{ it.createdAt }}.take(5)\n            if (recent.isEmpty()) {{\n                item {{ EmptyState(title = \"No entries yet\", message = \"Your latest items will show up here.\", icon = Icons.Filled.{}) }}\n            }}\n", s.icon));
        let click = open.map(|id| format!("onClick = {{ nav.open(Routes.{id}, entry.id) }}")).unwrap_or_default();
        o.push_str(&format!("            items(recent, key = {{ it.id }}) {{ entry ->\n                AppCard({click}) {{\n                    Text(entry.{title}.ifBlank {{ \"(untitled)\" }}, style = MaterialTheme.typography.titleMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)\n                    Text({}, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant, maxLines = 1)\n                }}\n            }}\n", subtitle_expr(spec, e, "entry")));
    }
    let actions: Vec<&Screen> = spec.screens.iter().filter(|x| x.id != s.id && matches!(x.kind.as_str(), "form")).take(3).collect();
    if !actions.is_empty() {
        o.push_str("            item { SectionHeader(\"Quick actions\") }\n            item {\n                Column(verticalArrangement = Arrangement.spacedBy(AppTokens.SpacingSmall)) {\n");
        for a in actions {
            o.push_str(&format!("                    AppButton(text = {}, onClick = {{ nav.open(Routes.{}) }}, icon = Icons.Filled.Add, modifier = Modifier.fillMaxWidth())\n", kt_string(&a.title.replace("Edit", "Add")), a.id));
        }
        o.push_str("                }\n            }\n");
    }
    o.push_str("        }\n    }\n}\n");
    o
}

fn stats(spec: &AppSpec, s: &Screen) -> String {
    let mut o = signature(s);
    for e in &spec.entities {
        let r = repo_property(&e.name);
        o.push_str(&format!("    val {r} by AppData.{r}.items.collectAsState()\n"));
    }
    o.push_str(&format!("\n    AppScreen(title = {}, nav = nav, showBack = {}) {{ padding ->\n", kt_string(&s.title), back_expr(s)));
    o.push_str("        Column(\n            modifier = Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState()).padding(AppTokens.Spacing),\n            verticalArrangement = Arrangement.spacedBy(AppTokens.Spacing),\n        ) {\n");
    if spec.entities.is_empty() {
        o.push_str("            EmptyState(title = \"No data\", message = \"Statistics appear when the app has data.\", icon = Icons.Filled.Info)\n");
    }
    for e in &spec.entities {
        let r = repo_property(&e.name);
        let noun = humanize(&e.name);
        o.push_str(&format!("            SectionHeader({})\n", kt_string(&noun)));
        o.push_str(&format!("            Row(horizontalArrangement = Arrangement.spacedBy(AppTokens.Spacing)) {{\n                StatCard(label = \"Total\", value = {r}.size.toString(), modifier = Modifier.weight(1f))\n                StatCard(label = \"This week\", value = {r}.count {{ it.createdAt >= Formatters.lastDays(7).first() }}.toString(), modifier = Modifier.weight(1f))\n            }}\n"));
        if let Some(b) = bool_field(e) {
            o.push_str(&format!("            AppCard {{\n                ProgressRow(label = {}, progress = if ({r}.isEmpty()) 0f else {r}.count {{ it.{} }}.toFloat() / {r}.size)\n            }}\n", kt_string(&b.label), b.name));
        }
        for f in e.fields.iter().filter(|f| matches!(f.ty.as_str(), "Int" | "Long" | "Double")).take(3) {
            let sum = if f.ty == "Double" { format!("Formatters.number({r}.sumOf {{ it.{} }})", f.name) } else { format!("{r}.sumOf {{ it.{}.toLong() }}.toString()", f.name) };
            let avg = format!("if ({r}.isEmpty()) \"—\" else Formatters.number({r}.map {{ it.{}.toDouble() }}.average())", f.name);
            o.push_str(&format!("            Row(horizontalArrangement = Arrangement.spacedBy(AppTokens.Spacing)) {{\n                StatCard(label = {}, value = {sum}, modifier = Modifier.weight(1f))\n                StatCard(label = {}, value = {avg}, modifier = Modifier.weight(1f))\n            }}\n",
                kt_string(&format!("{} (sum)", f.label)), kt_string(&format!("{} (avg)", f.label))));
        }
        if let Some(c) = choice_field(e) {
            o.push_str(&format!("            AppCard {{\n                Text({}, style = MaterialTheme.typography.titleMedium)\n                Spacer(Modifier.height(AppTokens.SpacingSmall))\n                val options = {}\n                SimpleBarChart(values = options.map {{ o -> {r}.count {{ it.{} == o }}.toFloat() }}, labels = options)\n            }}\n",
                kt_string(&format!("By {}", c.label.to_lowercase())), kt_list(&c.options), c.name));
        }
        for rf in e.fields.iter().filter(|f| f.ty == "Relation").take(1) {
            if let Some(t) = rf.target.as_deref().and_then(|t| spec.entity(t)) {
                let tr = repo_property(&t.name);
                o.push_str(&format!("            AppCard {{\n                Text({}, style = MaterialTheme.typography.titleMedium)\n                AppData.{tr}.items.collectAsState().value.map {{ t -> t.{} to {r}.count {{ it.{} == t.id }} }}.sortedByDescending {{ it.second }}.take(8).forEach {{ (name, count) ->\n                    ProgressRow(label = name.ifBlank {{ \"(untitled)\" }} + \" (\" + count + \")\", progress = if ({r}.isEmpty()) 0f else count.toFloat() / {r}.size)\n                }}\n            }}\n",
                    kt_string(&format!("By {}", rf.label.to_lowercase())), title_field(t).name, rf.name));
            }
        }
        o.push_str(&format!("            AppCard {{\n                Text(\"Added per day\", style = MaterialTheme.typography.titleMedium)\n                Spacer(Modifier.height(AppTokens.SpacingSmall))\n                val days = Formatters.lastDays(7)\n                SimpleBarChart(\n                    values = days.map {{ d -> {r}.count {{ Formatters.startOfDay(it.createdAt) == d }}.toFloat() }},\n                    labels = days.map {{ Formatters.shortDay(it) }},\n                )\n            }}\n"));
    }
    o.push_str("        }\n    }\n}\n");
    o
}

fn settings(spec: &AppSpec, s: &Screen) -> String {
    let mut o = signature(s);
    o.push_str("    val themeMode by AppData.settings.themeMode.collectAsState()\n    val notifications by AppData.settings.notifications.collectAsState()\n    var confirmClear by remember { mutableStateOf<String?>(null) }\n");
    if spec.has_auth() { o.push_str("    val user by AppData.auth.currentUser.collectAsState()\n"); }
    o.push_str(&format!("\n    AppScreen(title = {}, nav = nav, showBack = {}) {{ padding ->\n", kt_string(&s.title), back_expr(s)));
    o.push_str("        Column(\n            modifier = Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState()).padding(AppTokens.Spacing),\n            verticalArrangement = Arrangement.spacedBy(AppTokens.SpacingSmall),\n        ) {\n");
    if spec.has_auth() {
        o.push_str("            SectionHeader(\"Account\")\n            AppCard {\n                Text(AppData.auth.displayName(user), style = MaterialTheme.typography.titleMedium)\n                Text(user ?: \"\", style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)\n                Spacer(Modifier.height(AppTokens.SpacingSmall))\n                AppButton(text = \"Sign out\", icon = Icons.Filled.ExitToApp, onClick = {\n                    AppData.auth.logout()\n                    nav.replaceAll(Routes.Start)\n                })\n            }\n");
    }
    if spec.tech.dark_mode {
        o.push_str("            SectionHeader(\"Appearance\")\n            AppCard {\n                listOf(\"system\" to \"Follow system\", \"light\" to \"Light\", \"dark\" to \"Dark\").forEach { (mode, label) ->\n                    Row(\n                        modifier = Modifier.fillMaxWidth().clickable { AppData.settings.setThemeMode(mode) }.padding(vertical = 4.dp),\n                        verticalAlignment = Alignment.CenterVertically,\n                    ) {\n                        RadioButton(selected = themeMode == mode, onClick = { AppData.settings.setThemeMode(mode) })\n                        Text(label, style = MaterialTheme.typography.bodyLarge)\n                    }\n                }\n            }\n");
    }
    o.push_str("            SectionHeader(\"Notifications\")\n            AppCard {\n                Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {\n                    Text(\"Reminders\", modifier = Modifier.weight(1f), style = MaterialTheme.typography.bodyLarge)\n                    Switch(checked = notifications, onCheckedChange = { AppData.settings.setNotifications(it) })\n                }\n            }\n");
    if !spec.entities.is_empty() {
        o.push_str("            SectionHeader(\"Data\")\n            AppCard {\n");
        for e in &spec.entities {
            o.push_str(&format!("                TextButton(onClick = {{ confirmClear = \"{}\" }}) {{ Text({}) }}\n", e.name, kt_string(&format!("Delete all {}", humanize(&repo_property(&e.name)).to_lowercase()))));
        }
        o.push_str("            }\n");
    }
    if spec.tech.privacy_report {
        o.push_str("            SectionHeader(\"Privacy\")\n            AppCard {\n");
        for line in privacy_lines(spec) {
            o.push_str(&format!("                Row(verticalAlignment = Alignment.Top) {{\n                    Icon(Icons.Filled.Lock, contentDescription = null, modifier = Modifier.size(16.dp).padding(top = 2.dp), tint = MaterialTheme.colorScheme.primary)\n                    Spacer(Modifier.width(8.dp))\n                    Text({}, style = MaterialTheme.typography.bodyMedium)\n                }}\n                Spacer(Modifier.height(4.dp))\n", kt_string(&line)));
        }
        o.push_str("            }\n");
    }
    if spec.tech.privacy_report && spec.tech.encrypt_data && spec.tech.storage != "none" {
        o.push_str(&format!("            val keyPlace = remember {{ {}.util.Crypto.keyLocation() }}\n            Text(\"Encryption key stored in: \" + keyPlace, style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)\n", spec.package));
    }
    if spec.tech.app_lock != "none" {
        o.push_str(&format!("            SectionHeader(\"App lock\")\n            AppCard {{\n                {}.security.LockSettings()\n            }}\n", spec.package));
    }
    if spec.tech.wipe_button {
        o.push_str("            AppButton(text = \"Erase all data\", icon = Icons.Filled.Delete, modifier = Modifier.fillMaxWidth(), onClick = { confirmClear = \"__ALL__\" })\n");
    }
    o.push_str(&format!("            SectionHeader(\"About\")\n            AppCard {{\n                Text({}, style = MaterialTheme.typography.titleMedium)\n                Text(\"Version 1.0 · Made with Local Android Studio\", style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)\n            }}\n        }}\n    }}\n\n", kt_string(&spec.name)));
    o.push_str("    confirmClear?.let { which ->\n        ConfirmDialog(\n            title = if (which == \"__ALL__\") \"Erase all data?\" else \"Delete all data?\",\n            text = if (which == \"__ALL__\") \"Every item, every setting and the encryption key are deleted from this device. This cannot be undone.\" else \"All entries will be removed from this device.\",\n            confirmLabel = if (which == \"__ALL__\") \"Erase\" else \"Delete\",\n            onConfirm = {\n                when (which) {\n");
    if spec.tech.wipe_button {
        o.push_str("                    \"__ALL__\" -> {\n                        AppData.eraseAll()\n                        nav.replaceAll(Routes.Start)\n                    }\n");
    }
    for e in &spec.entities {
        o.push_str(&format!("                    \"{}\" -> AppData.{}.clear()\n", e.name, repo_property(&e.name)));
    }
    o.push_str("                }\n            },\n            onDismiss = { confirmClear = null },\n        )\n    }\n}\n");
    o
}

/// Short, true statements about the app's privacy, from the configuration (shown in the settings screen).
pub fn privacy_lines(spec: &AppSpec) -> Vec<String> {
    let t = &spec.tech;
    let mut v = vec![];
    v.push(match (t.storage.as_str(), t.encrypt_data) {
        ("none", _) => "Nothing is saved; your entries disappear when the app closes.".to_string(),
        (_, true) => "Your data is stored only on this phone, encrypted with a key that never leaves it.".to_string(),
        _ => "Your data is stored only on this phone.".to_string(),
    });
    if t.no_network { v.push("This app has no internet access and cannot send anything.".into()); }
    if t.no_backup { v.push("Your data is not included in backups or copied to other phones.".into()); }
    match t.app_lock.as_str() {
        "pin" => v.push("The app is locked with your PIN every time it leaves the screen.".into()),
        "pin_biometric" => v.push("The app is locked with your PIN or fingerprint every time it leaves the screen.".into()),
        _ => {}
    }
    if t.wipe_after_failures { v.push("After 10 wrong PINs everything is erased.".into()); }
    if t.block_screenshots { v.push("Screenshots and screen recordings are blocked.".into()); }
    if t.incognito_keyboard { v.push("The keyboard is asked not to learn what you type.".into()); }
    match crate::android::techconfig::retention_days(t) { 0 => {}, d => v.push(format!("Items older than {d} days are deleted automatically.")) }
    v.push("No trackers, analytics or ads.".into());
    if spec.permissions.is_empty() { v.push("No access to location, camera, contacts or files.".into()); }
    v
}

fn login(spec: &AppSpec, s: &Screen) -> String {
    let reg = spec.screens.iter().find(|x| x.kind == "register").map(|x| x.id.clone()).unwrap_or_else(|| s.id.clone());
    let mut o = signature(s);
    o.push_str(&format!(r#"    var email by remember {{ mutableStateOf("") }}
    var password by remember {{ mutableStateOf("") }}
    var error by remember {{ mutableStateOf<String?>(null) }}
    LaunchedEffect(Unit) {{
        if (AppData.auth.currentUser.value != null) nav.replaceAll(Routes.Home)
    }}
    AppScreen(title = {title}, nav = nav) {{ padding ->
        Column(
            modifier = Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState()).padding(AppTokens.SpacingLarge),
            verticalArrangement = Arrangement.spacedBy(AppTokens.Spacing),
        ) {{
            Text({app}, style = MaterialTheme.typography.headlineMedium)
            Text("Sign in to continue", style = MaterialTheme.typography.bodyLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)
            OutlinedTextField(
                value = email,
                onValueChange = {{ email = it }},
                label = {{ Text("E-mail") }},
                singleLine = true,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Email),
                modifier = Modifier.fillMaxWidth(),
            )
            OutlinedTextField(
                value = password,
                onValueChange = {{ password = it }},
                label = {{ Text("Password") }},
                singleLine = true,
                visualTransformation = PasswordVisualTransformation(),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
                modifier = Modifier.fillMaxWidth(),
            )
            error?.let {{ Text(it, color = MaterialTheme.colorScheme.error) }}
            AppButton(text = "Sign in", icon = Icons.Filled.Lock, modifier = Modifier.fillMaxWidth(), onClick = {{
                error = AppData.auth.login(email, password)
                if (error == null) nav.replaceAll(Routes.Home)
            }})
            TextButton(onClick = {{ nav.open(Routes.{reg}) }}, modifier = Modifier.fillMaxWidth()) {{
                Text("No account yet? Create one")
            }}
        }}
    }}
}}
"#, title = kt_string(&s.title), app = kt_string(&spec.name), reg = reg));
    o
}

fn register(spec: &AppSpec, s: &Screen) -> String {
    let mut o = signature(s);
    let _ = spec;
    o.push_str(&format!(r#"    var name by remember {{ mutableStateOf("") }}
    var email by remember {{ mutableStateOf("") }}
    var password by remember {{ mutableStateOf("") }}
    var repeat by remember {{ mutableStateOf("") }}
    var error by remember {{ mutableStateOf<String?>(null) }}
    AppScreen(title = {title}, nav = nav, showBack = nav.canGoBack()) {{ padding ->
        Column(
            modifier = Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState()).padding(AppTokens.SpacingLarge),
            verticalArrangement = Arrangement.spacedBy(AppTokens.Spacing),
        ) {{
            Text("Your account is stored on this device only.", style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            OutlinedTextField(value = name, onValueChange = {{ name = it }}, label = {{ Text("Name") }}, singleLine = true, modifier = Modifier.fillMaxWidth())
            OutlinedTextField(
                value = email,
                onValueChange = {{ email = it }},
                label = {{ Text("E-mail") }},
                singleLine = true,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Email),
                modifier = Modifier.fillMaxWidth(),
            )
            OutlinedTextField(
                value = password,
                onValueChange = {{ password = it }},
                label = {{ Text("Password (min. 8 characters)") }},
                singleLine = true,
                visualTransformation = PasswordVisualTransformation(),
                modifier = Modifier.fillMaxWidth(),
            )
            OutlinedTextField(
                value = repeat,
                onValueChange = {{ repeat = it }},
                label = {{ Text("Repeat password") }},
                singleLine = true,
                visualTransformation = PasswordVisualTransformation(),
                modifier = Modifier.fillMaxWidth(),
            )
            error?.let {{ Text(it, color = MaterialTheme.colorScheme.error) }}
            AppButton(text = "Create account", icon = Icons.Filled.Person, modifier = Modifier.fillMaxWidth(), onClick = {{
                error = if (password != repeat) "The passwords are not the same" else AppData.auth.register(name, email, password)
                if (error == null) nav.replaceAll(Routes.Home)
            }})
        }}
    }}
}}
"#, title = kt_string(&s.title)));
    o
}


/// A number-formatting helper call used by the tool screens (fixed decimals, US locale so the decimal mark is a dot).
fn fmt(expr: &str, decimals: u32) -> String {
    format!("String.format(java.util.Locale.US, \"%.{decimals}f\", {expr})")
}

/// A calculator / converter: input fields and computed results. Fully implemented; needs no AI.
fn calculator(_spec: &AppSpec, s: &Screen) -> String {
    let t = s.tool.as_ref().expect("calculator needs a tool spec");
    let mut o = signature(s);
    // state
    for i in &t.inputs {
        if i.choices.is_empty() {
            let init = if i.default != 0.0 { trim_num(i.default) } else { String::new() };
            o.push_str(&format!("    var {}Text by remember {{ mutableStateOf({}) }}\n", i.name, kt_string(&init)));
        } else {
            o.push_str(&format!("    var {}Sel by remember {{ mutableIntStateOf(0) }}\n", i.name));
            o.push_str(&format!("    val {0}Labels = listOf({1})\n    val {0}Values = listOf({2})\n", i.name,
                i.choices.iter().map(|c| kt_string(&c.label)).collect::<Vec<_>>().join(", "),
                i.choices.iter().map(|c| dbl(c.value)).collect::<Vec<_>>().join(", ")));
        }
    }
    // derived Double values (named exactly as the formula variables)
    for i in &t.inputs {
        if i.choices.is_empty() {
            o.push_str(&format!("    val {0} = {0}Text.toDoubleOrNull() ?: 0.0\n", i.name));
        } else {
            o.push_str(&format!("    val {0} = {0}Values.getOrElse({0}Sel) {{ 0.0 }}\n", i.name));
        }
    }
    o.push_str(&format!("    AppScreen(title = {}, nav = nav, showBack = {}) {{ padding ->\n", kt_string(&s.title), back_expr(s)));
    o.push_str("        Column(\n            modifier = Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState()).padding(AppTokens.Spacing),\n            verticalArrangement = Arrangement.spacedBy(AppTokens.Spacing),\n        ) {\n");
    if !s.description.is_empty() {
        o.push_str(&format!("            Text({}, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)\n", kt_string(&s.description)));
    }
    // inputs UI
    o.push_str("            AppCard {\n                Column(verticalArrangement = Arrangement.spacedBy(AppTokens.SpacingSmall)) {\n");
    for i in &t.inputs {
        let label = if i.unit.is_empty() { i.label.clone() } else { format!("{} ({})", i.label, i.unit) };
        if i.choices.is_empty() {
            o.push_str(&format!("                    OutlinedTextField(value = {0}Text, onValueChange = {{ {0}Text = it.filter {{ c -> c.isDigit() || c == '.' || c == '-' }} }}, label = {{ Text({1}) }}, singleLine = true, keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number), modifier = Modifier.fillMaxWidth())\n", i.name, kt_string(&label)));
        } else {
            o.push_str(&format!("                    ChoiceChips(label = {1}, options = {0}Labels, selected = {0}Labels.getOrElse({0}Sel) {{ \"\" }}, onSelect = {{ {0}Sel = {0}Labels.indexOf(it).coerceAtLeast(0) }})\n", i.name, kt_string(&label)));
        }
    }
    o.push_str("                }\n            }\n");
    // outputs
    for (idx, out) in t.outputs.iter().enumerate() {
        o.push_str(&format!("            val out{idx} = {}\n", out.expression));
        let valexpr = format!("(if (out{idx}.isFinite()) {} else \"—\")", fmt(&format!("out{idx}"), out.decimals));
        let unit = if out.unit.is_empty() { String::new() } else { format!(" + {}", kt_string(&format!(" {}", out.unit))) };
        o.push_str("            AppCard {\n");
        o.push_str(&format!("                Text({}, style = MaterialTheme.typography.labelLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)\n", kt_string(&out.label)));
        o.push_str(&format!("                Text({valexpr}{unit}, style = MaterialTheme.typography.headlineMedium, color = MaterialTheme.colorScheme.primary)\n"));
        o.push_str("            }\n");
    }
    o.push_str("        }\n    }\n}\n");
    o
}

/// One or more counters with +/- buttons and a reset. Fully implemented.
fn counter(_spec: &AppSpec, s: &Screen) -> String {
    let t = s.tool.as_ref().expect("counter needs a tool spec");
    let mut o = signature(s);
    for (idx, c) in t.counters.iter().enumerate() {
        o.push_str(&format!("    var c{idx} by remember {{ mutableDoubleStateOf({}) }}\n", dbl(c.start)));
    }
    o.push_str(&format!("    AppScreen(title = {}, nav = nav, showBack = {}) {{ padding ->\n", kt_string(&s.title), back_expr(s)));
    o.push_str("        Column(\n            modifier = Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState()).padding(AppTokens.Spacing),\n            verticalArrangement = Arrangement.spacedBy(AppTokens.Spacing),\n        ) {\n");
    for (idx, c) in t.counters.iter().enumerate() {
        let step = dbl(c.step);
        o.push_str("            AppCard {\n                Column(horizontalAlignment = Alignment.CenterHorizontally, modifier = Modifier.fillMaxWidth()) {\n");
        o.push_str(&format!("                    Text({}, style = MaterialTheme.typography.titleMedium)\n", kt_string(&c.name)));
        o.push_str(&format!("                    Text({}, style = MaterialTheme.typography.displaySmall, color = MaterialTheme.colorScheme.primary)\n", fmt(&format!("c{idx}"), 0)));
        o.push_str("                    Row(horizontalArrangement = Arrangement.spacedBy(AppTokens.Spacing)) {\n");
        o.push_str(&format!("                        FilledTonalButton(onClick = {{ c{idx} -= {step} }}) {{ Text(\"−\") }}\n"));
        o.push_str(&format!("                        FilledTonalButton(onClick = {{ c{idx} += {step} }}) {{ Text(\"+\") }}\n"));
        o.push_str("                    }\n                }\n            }\n");
    }
    let resets: String = (0..t.counters.len()).map(|idx| format!("c{idx} = {}", dbl(t.counters[idx].start))).collect::<Vec<_>>().join("; ");
    o.push_str(&format!("            AppButton(text = \"Reset\", icon = Icons.Filled.Refresh, onClick = {{ {resets} }}, modifier = Modifier.fillMaxWidth())\n"));
    o.push_str("        }\n    }\n}\n");
    o
}

/// A countdown timer (or stopwatch when duration is 0). Fully implemented with a coroutine tick.
fn timer(_spec: &AppSpec, s: &Screen) -> String {
    let t = s.tool.as_ref().expect("timer needs a tool spec");
    let dur = t.duration_seconds;
    let countdown = dur > 0;
    let mut o = signature(s);
    o.push_str(&format!("    val total = {dur}\n"));
    o.push_str(&format!("    var seconds by remember {{ mutableIntStateOf({}) }}\n", if countdown { "total" } else { "0" }));
    o.push_str("    var running by remember { mutableStateOf(false) }\n");
    o.push_str("    LaunchedEffect(running) {\n        while (running) {\n            kotlinx.coroutines.delay(1000)\n");
    if countdown {
        o.push_str("            if (seconds > 0) seconds-- else running = false\n");
    } else {
        o.push_str("            seconds++\n");
    }
    o.push_str("        }\n    }\n");
    o.push_str(&format!("    AppScreen(title = {}, nav = nav, showBack = {}) {{ padding ->\n", kt_string(&s.title), back_expr(s)));
    o.push_str("        Column(\n            modifier = Modifier.fillMaxSize().padding(padding).padding(AppTokens.Spacing),\n            verticalArrangement = Arrangement.spacedBy(AppTokens.Spacing),\n            horizontalAlignment = Alignment.CenterHorizontally,\n        ) {\n");
    if !s.description.is_empty() {
        o.push_str(&format!("            Text({}, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)\n", kt_string(&s.description)));
    }
    o.push_str("            Spacer(Modifier.height(AppTokens.Spacing))\n");
    o.push_str("            val mm = seconds / 60\n            val ss = seconds % 60\n");
    o.push_str("            Text(String.format(java.util.Locale.US, \"%02d:%02d\", mm, ss), style = MaterialTheme.typography.displayLarge, color = MaterialTheme.colorScheme.primary)\n");
    o.push_str("            Spacer(Modifier.height(AppTokens.Spacing))\n");
    o.push_str("            Row(horizontalArrangement = Arrangement.spacedBy(AppTokens.Spacing)) {\n");
    o.push_str("                Button(onClick = { running = !running }) { Text(if (running) \"Pause\" else \"Start\") }\n");
    let reset_val = if countdown { "total" } else { "0" };
    o.push_str(&format!("                OutlinedButton(onClick = {{ running = false; seconds = {reset_val} }}) {{ Text(\"Reset\") }}\n"));
    o.push_str("            }\n");
    o.push_str("        }\n    }\n}\n");
    o
}

/// Format an f64 for Kotlin source: integers without a trailing .0 string, otherwise the plain number.
fn trim_num(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 { format!("{}", n as i64) } else { format!("{n}") }
}

/// Format an f64 as a Kotlin Double literal (always has a decimal point), e.g. 0 -> "0.0".
fn dbl(n: f64) -> String {
    if n.fract() == 0.0 && n.abs() < 1e15 { format!("{}.0", n as i64) } else { format!("{n}") }
}

/// A randomizer: pick a random item from a fixed list, or a random number in a range. Fully implemented.
fn randomizer(_spec: &AppSpec, s: &Screen) -> String {
    let t = s.tool.as_ref().expect("randomizer needs a tool spec");
    let mut o = signature(s);
    let has_items = !t.items.is_empty();
    if has_items {
        o.push_str(&format!("    val options = listOf({})
", t.items.iter().map(|i| kt_string(i)).collect::<Vec<_>>().join(", ")));
        o.push_str("    var result by remember { mutableStateOf(options[0]) }
");
    } else {
        o.push_str(&format!("    val lo = {}
    val hi = {}
", t.min, t.max));
        o.push_str("    var result by remember { mutableStateOf(lo.toString()) }
");
    }
    o.push_str(&format!("    AppScreen(title = {}, nav = nav, showBack = {}) {{ padding ->
", kt_string(&s.title), back_expr(s)));
    o.push_str("        Column(
            modifier = Modifier.fillMaxSize().padding(padding).padding(AppTokens.Spacing),
            verticalArrangement = Arrangement.spacedBy(AppTokens.Spacing),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
");
    if !s.description.is_empty() {
        o.push_str(&format!("            Text({}, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
", kt_string(&s.description)));
    }
    o.push_str("            Spacer(Modifier.weight(1f))
");
    o.push_str("            Text(result, style = MaterialTheme.typography.displayLarge, color = MaterialTheme.colorScheme.primary)
");
    o.push_str("            Spacer(Modifier.weight(1f))
");
    if has_items {
        o.push_str("            Button(onClick = { result = options.random() }, modifier = Modifier.fillMaxWidth()) { Text(\"Pick\") }\n");
    } else {
        o.push_str("            Button(onClick = { result = (lo..hi).random().toString() }, modifier = Modifier.fillMaxWidth()) { Text(\"Roll\") }\n");
    }
    o.push_str("        }
    }
}
");
    o
}

/// Tic-tac-toe: a two-player hot-seat game on a 3×3 board with win/draw detection. Fully implemented.
fn tictactoe(_spec: &AppSpec, s: &Screen) -> String {
    let mut o = signature(s);
    o.push_str(
r#"    var board by remember { mutableStateOf(List(9) { "" }) }
    var xTurn by remember { mutableStateOf(true) }
    val lines = listOf(
        listOf(0, 1, 2), listOf(3, 4, 5), listOf(6, 7, 8),
        listOf(0, 3, 6), listOf(1, 4, 7), listOf(2, 5, 8),
        listOf(0, 4, 8), listOf(2, 4, 6),
    )
    val winner = lines.firstNotNullOfOrNull { line ->
        val a = board[line[0]]
        if (a.isNotEmpty() && a == board[line[1]] && a == board[line[2]]) a else null
    }
    val full = board.none { it.isEmpty() }
    val status = when {
        winner != null -> winner + " wins!"
        full -> "It's a draw"
        else -> (if (xTurn) "X" else "O") + " to move"
    }
"#);
    o.push_str(&format!("    AppScreen(title = {}, nav = nav, showBack = {}) {{ padding ->\n", kt_string(&s.title), back_expr(s)));
    o.push_str(
r#"        Column(
            modifier = Modifier.fillMaxSize().padding(padding).padding(AppTokens.Spacing),
            verticalArrangement = Arrangement.spacedBy(AppTokens.Spacing),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text(status, style = MaterialTheme.typography.headlineSmall, color = MaterialTheme.colorScheme.primary)
            for (row in 0 until 3) {
                Row(horizontalArrangement = Arrangement.spacedBy(AppTokens.SpacingSmall)) {
                    for (col in 0 until 3) {
                        val i = row * 3 + col
                        FilledTonalButton(
                            onClick = {
                                if (board[i].isEmpty() && winner == null) {
                                    board = board.toMutableList().also { it[i] = if (xTurn) "X" else "O" }
                                    xTurn = !xTurn
                                }
                            },
                            modifier = Modifier.testTag("cell" + i).size(88.dp),
                        ) {
                            Text(board[i], style = MaterialTheme.typography.headlineMedium)
                        }
                    }
                }
            }
            AppButton(
                text = "New game",
                icon = Icons.Filled.Refresh,
                onClick = { board = List(9) { "" }; xTurn = true },
                modifier = Modifier.fillMaxWidth(),
            )
        }
    }
}
"#);
    o
}

/// Guess the number: the app picks a secret number in a range and gives higher/lower hints. Fully implemented.
fn guess(_spec: &AppSpec, s: &Screen) -> String {
    let t = s.tool.as_ref().expect("guess needs a tool spec");
    let mut o = signature(s);
    o.push_str(&format!("    val lo = {}\n    val hi = {}\n", t.min, t.max));
    o.push_str(
r#"    var target by remember { mutableIntStateOf((lo..hi).random()) }
    var entry by remember { mutableStateOf("") }
    var tries by remember { mutableIntStateOf(0) }
    var done by remember { mutableStateOf(false) }
    var hint by remember { mutableStateOf("I picked a number between " + lo + " and " + hi + ".") }
"#);
    o.push_str(&format!("    AppScreen(title = {}, nav = nav, showBack = {}) {{ padding ->\n", kt_string(&s.title), back_expr(s)));
    o.push_str(
r#"        Column(
            modifier = Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState()).padding(AppTokens.Spacing),
            verticalArrangement = Arrangement.spacedBy(AppTokens.Spacing),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text(hint, style = MaterialTheme.typography.titleLarge, color = MaterialTheme.colorScheme.primary)
            Text("Tries: " + tries, style = MaterialTheme.typography.bodyMedium, color = MaterialTheme.colorScheme.onSurfaceVariant)
            OutlinedTextField(
                value = entry,
                onValueChange = { entry = it.filter { c -> c.isDigit() } },
                label = { Text("Your guess") },
                singleLine = true,
                enabled = !done,
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
                modifier = Modifier.testTag("guess_entry").fillMaxWidth(),
            )
            AppButton(
                text = "Check",
                icon = Icons.Filled.Done,
                enabled = !done,
                modifier = Modifier.fillMaxWidth(),
                onClick = {
                    val g = entry.toIntOrNull()
                    if (g != null) {
                        tries++
                        hint = when {
                            g < target -> "Too low — try higher."
                            g > target -> "Too high — try lower."
                            else -> { done = true; "Correct! You got it in " + tries + " tries." }
                        }
                        entry = ""
                    }
                },
            )
            AppButton(
                text = "New game",
                icon = Icons.Filled.Refresh,
                modifier = Modifier.fillMaxWidth(),
                onClick = {
                    target = (lo..hi).random()
                    tries = 0
                    entry = ""
                    done = false
                    hint = "I picked a number between " + lo + " and " + hi + "."
                },
            )
        }
    }
}
"#);
    o
}

/// Rock–paper–scissors against the device, with a running score. Fully implemented.
fn rps(_spec: &AppSpec, s: &Screen) -> String {
    let mut o = signature(s);
    o.push_str(
r#"    val moves = listOf("Rock", "Paper", "Scissors")
    var you by remember { mutableStateOf("") }
    var cpu by remember { mutableStateOf("") }
    var outcome by remember { mutableStateOf("Make your move") }
    var wins by remember { mutableIntStateOf(0) }
    var losses by remember { mutableIntStateOf(0) }
    var draws by remember { mutableIntStateOf(0) }
"#);
    o.push_str(&format!("    AppScreen(title = {}, nav = nav, showBack = {}) {{ padding ->\n", kt_string(&s.title), back_expr(s)));
    o.push_str(
r#"        Column(
            modifier = Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState()).padding(AppTokens.Spacing),
            verticalArrangement = Arrangement.spacedBy(AppTokens.Spacing),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text(outcome, style = MaterialTheme.typography.headlineSmall, color = MaterialTheme.colorScheme.primary)
            if (you.isNotEmpty()) {
                Text("You: " + you + "   ·   Device: " + cpu, style = MaterialTheme.typography.bodyLarge)
            }
            Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(AppTokens.SpacingSmall)) {
                StatCard(label = "Won", value = wins.toString(), modifier = Modifier.weight(1f))
                StatCard(label = "Lost", value = losses.toString(), modifier = Modifier.weight(1f))
                StatCard(label = "Draw", value = draws.toString(), modifier = Modifier.weight(1f))
            }
            moves.forEach { move ->
                AppButton(
                    text = move,
                    modifier = Modifier.fillMaxWidth(),
                    onClick = {
                        val c = moves.random()
                        you = move
                        cpu = c
                        outcome = when {
                            move == c -> { draws++; "It's a draw" }
                            (move == "Rock" && c == "Scissors") || (move == "Paper" && c == "Rock") || (move == "Scissors" && c == "Paper") -> { wins++; "You win!" }
                            else -> { losses++; "You lose" }
                        }
                    },
                )
            }
            AppButton(
                text = "Reset score",
                icon = Icons.Filled.Refresh,
                modifier = Modifier.fillMaxWidth(),
                onClick = { wins = 0; losses = 0; draws = 0; you = ""; cpu = ""; outcome = "Make your move" },
            )
        }
    }
}
"#);
    o
}

fn custom(spec: &AppSpec, s: &Screen) -> String {
    let mut o = signature(s);
    let desc = if s.description.is_empty() { spec.description.clone() } else { s.description.clone() };
    o.push_str(&format!("    AppScreen(title = {}, nav = nav, showBack = {}) {{ padding ->\n", kt_string(&s.title), back_expr(s)));
    o.push_str("        Column(\n            modifier = Modifier.fillMaxSize().padding(padding).verticalScroll(rememberScrollState()).padding(AppTokens.Spacing),\n            verticalArrangement = Arrangement.spacedBy(AppTokens.Spacing),\n        ) {\n");
    o.push_str(&format!("            AppCard {{\n                Icon(Icons.Filled.{}, contentDescription = null, tint = MaterialTheme.colorScheme.primary)\n                Spacer(Modifier.height(AppTokens.SpacingSmall))\n                Text({}, style = MaterialTheme.typography.titleLarge)\n                Text({}, style = MaterialTheme.typography.bodyLarge, color = MaterialTheme.colorScheme.onSurfaceVariant)\n            }}\n",
        s.icon, kt_string(&s.title), kt_string(&desc)));
    let others: Vec<&Screen> = spec.screens.iter().filter(|x| x.id != s.id && !matches!(x.kind.as_str(), "form" | "detail" | "login" | "register")).take(4).collect();
    for x in others {
        o.push_str(&format!("            AppButton(text = {}, onClick = {{ nav.open(Routes.{}) }}, icon = Icons.Filled.{}, modifier = Modifier.fillMaxWidth())\n", kt_string(&x.title), x.id, x.icon));
    }
    o.push_str("        }\n    }\n}\n");
    o
}

/// True when the baseline of this screen kind fully implements it (custom screens need the AI).
pub fn baseline_is_complete(kind: &str) -> bool {
    !matches!(kind, "custom")
}

/// Screen kinds that the deterministic generator fully implements (no AI needed).
pub fn is_tool_kind(kind: &str) -> bool { matches!(kind, "calculator" | "counter" | "timer" | "randomizer" | "tictactoe" | "guess" | "rps") }

#[cfg(test)]
mod robustness {
    use crate::android::kotlin_check::check_screen;
    use crate::android::techconfig::TechConfig;
    use crate::android::{generic, templates};

    /// The baseline screens are the fallback used whenever the AI fails, so every one of them, for every
    /// template and a matrix of configurations, must pass the Kotlin checker with no remaining problems.
    #[test]
    fn every_baseline_screen_is_valid_for_every_config() {
        let configs = vec![
            TechConfig::default(),
            TechConfig { architecture: "mvvm".into(), ..Default::default() },
            TechConfig { storage: "none".into(), ..Default::default() },
            TechConfig { app_lock: "pin_biometric".into(), duress_pin: true, wipe_after_failures: true, block_screenshots: true, ..Default::default() },
            TechConfig { navigation: "drawer".into(), retention: "90d".into(), ..Default::default() },
            TechConfig { navigation: "tabs".into(), encrypt_data: false, ..Default::default() },
        ];
        for t in templates::list() {
            for cfg in &configs {
                let spec = templates::spec_with(t.id, "", "", Some(cfg.clone())).unwrap();
                for s in &spec.screens {
                    let base = generic::baseline_screen(&spec, s);
                    assert!(!base.contains("{{"), "{}::{} leaves a placeholder for {:?}", t.id, s.id, cfg.storage);
                    let r = check_screen(&spec, s, &base);
                    assert!(r.problems.is_empty(), "{}::{} ({:?}/{}): {:?}", t.id, s.id, cfg.architecture, cfg.navigation, r.problems);
                }
            }
        }
    }

    /// Odd specs must never panic and must never leave template placeholders.
    #[test]
    fn odd_specs_do_not_panic() {
        use crate::android::spec::normalize;
        use crate::android::spec::UserConfig;
        use serde_json::json;
        let cases = vec![
            json!({}),
            json!({"app_name": "", "entities": []}),
            json!({"entities": [{"name": "class", "fields": [{"name": "val", "type": "String"}, {"name": "val", "type": "Int"}]}]}),
            json!({"entities": [{"name": "Thing", "fields": []}], "screens": []}),
            json!({"entities": [{"name": "Ünïcødé Thing!!", "fields": [{"name": "123", "type": "weird"}]}]}),
            json!({"entities": [{"name": "A", "fields": [{"name": "b", "type": "Relation", "target": "Nope"}]}]}),
            json!({"app_name": "X".repeat(500), "entities": [{"name": "E", "fields": [{"name": "f", "type": "Choice", "options": []}]}]}),
        ];
        for raw in cases {
            let (spec, _) = normalize(&raw, &UserConfig::default(), "an app");
            let g = crate::android::scaffold::generate(&spec);
            for (name, code) in &g.files {
                assert!(!code.contains("{{"), "placeholder in {name}");
            }
        }
    }
}
