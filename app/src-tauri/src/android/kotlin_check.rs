//! Static validation and deterministic repair of AI-written screen files, before Gradle runs.
//! Cheap fixes here save expensive build + AI rounds: unknown icons, wrong function names, missing
//! itemId parameter, imports from libraries the project does not have, duplicate declarations of
//! generated classes, and the package/import header.
use crate::android::generic::standard_imports;
use crate::android::icons::{closest_core_icon, is_core_icon};
use crate::android::spec::{AppSpec, Screen};
use regex::Regex;

#[derive(Debug, Default, Clone, serde::Serialize)]
pub struct CheckResult {
    pub code: String,
    /// Deterministic changes that were applied.
    pub fixes: Vec<String>,
    /// Problems that remain (the AI is asked to fix these before building).
    pub problems: Vec<String>,
    /// Signs that something was left unimplemented.
    pub incomplete: Vec<String>,
}

const ALLOWED_IMPORT_PREFIXES: &[&str] = &[
    "androidx.compose.", "androidx.navigation.", "androidx.activity.", "androidx.core.", "androidx.lifecycle.compose.",
    "android.", "java.", "kotlin.", "kotlinx.coroutines.", "org.json.",
];

/// Remove comments and string contents so brace counting and pattern checks are not fooled.
pub fn strip_strings_and_comments(code: &str) -> String {
    let b: Vec<char> = code.chars().collect();
    let mut o = String::with_capacity(code.len());
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        let n = b.get(i + 1).copied().unwrap_or('\0');
        if c == '/' && n == '/' {
            while i < b.len() && b[i] != '\n' { i += 1; }
            continue;
        }
        if c == '/' && n == '*' {
            i += 2;
            while i + 1 < b.len() && !(b[i] == '*' && b[i + 1] == '/') { if b[i] == '\n' { o.push('\n'); } i += 1; }
            i += 2;
            continue;
        }
        if c == '"' && n == '"' && b.get(i + 2) == Some(&'"') {
            i += 3;
            while i + 2 < b.len() && !(b[i] == '"' && b[i + 1] == '"' && b[i + 2] == '"') { if b[i] == '\n' { o.push('\n'); } i += 1; }
            i += 3;
            o.push_str("\"\"");
            continue;
        }
        if c == '"' {
            o.push('"');
            i += 1;
            // Kotlin templates ${...} may contain braces and strings; skip them as a unit.
            while i < b.len() && b[i] != '"' && b[i] != '\n' {
                if b[i] == '\\' { i += 2; continue; }
                if b[i] == '$' && b.get(i + 1) == Some(&'{') {
                    let mut depth = 0;
                    while i < b.len() {
                        if b[i] == '{' { depth += 1; }
                        if b[i] == '}' { depth -= 1; if depth == 0 { break; } }
                        i += 1;
                    }
                }
                i += 1;
            }
            o.push('"');
            i += 1;
            continue;
        }
        if c == '\'' && i + 2 < b.len() {
            // char literal 'x' or '\n'
            if b[i + 1] == '\\' && i + 3 < b.len() && b[i + 3] == '\'' { o.push_str("' '"); i += 4; continue; }
            if b[i + 2] == '\'' { o.push_str("' '"); i += 3; continue; }
        }
        o.push(c);
        i += 1;
    }
    o
}

pub fn brace_balance(code: &str) -> (i64, i64) {
    let s = strip_strings_and_comments(code);
    let (mut curly, mut paren) = (0i64, 0i64);
    for c in s.chars() {
        match c { '{' => curly += 1, '}' => curly -= 1, '(' => paren += 1, ')' => paren -= 1, _ => {} }
    }
    (curly, paren)
}

/// Find the byte range of a top-level declaration `decl_re` (e.g. "data class Task") including its body.
fn top_level_decl_range(code: &str, decl: &Regex) -> Option<(usize, usize)> {
    let m = decl.find(code)?;
    // include preceding annotations/comments on the same declaration line start
    let start = code[..m.start()].rfind('\n').map(|x| x + 1).unwrap_or(0);
    let bytes = code.as_bytes();
    let mut i = m.end();
    // A declaration without body ends at the line end (e.g. `data class X(val a: Int)` without braces)
    let mut depth_paren = 0i32;
    while i < bytes.len() {
        match bytes[i] {
            b'(' => depth_paren += 1,
            b')' => depth_paren -= 1,
            b'{' if depth_paren == 0 => break,
            b'\n' if depth_paren == 0 => {
                // look ahead: next non-space char is '{' ?
                let rest = code[i..].trim_start();
                if !rest.starts_with('{') { return Some((start, i)); }
            }
            _ => {}
        }
        i += 1;
    }
    if i >= bytes.len() { return Some((start, bytes.len())); }
    let mut depth = 0i32;
    while i < bytes.len() {
        match bytes[i] {
            b'{' => depth += 1,
            b'}' => { depth -= 1; if depth == 0 { return Some((start, i + 1)); } }
            _ => {}
        }
        i += 1;
    }
    Some((start, bytes.len()))
}

pub fn check_screen(spec: &AppSpec, screen: &Screen, raw: &str) -> CheckResult {
    let mut r = CheckResult::default();
    let mut code = raw.replace("\r\n", "\n");

    // 1. collect and drop package + imports
    let mut extra_imports: Vec<String> = vec![];
    let pkg = &spec.package;
    let header = standard_imports(pkg);
    let mut body = String::new();
    for line in code.lines() {
        let t = line.trim();
        if t.starts_with("package ") { continue; }
        if let Some(imp) = t.strip_prefix("import ") {
            let imp = imp.trim().trim_end_matches(';').to_string();
            // Apps without entities have no data.model package: never keep that import.
            let dead_model = spec.entities.is_empty() && imp.starts_with(&format!("{pkg}.data.model"));
            let allowed = !dead_model && (ALLOWED_IMPORT_PREFIXES.iter().any(|p| imp.starts_with(p)) || imp.starts_with(&format!("{pkg}.")));
            let wrong_icons = imp.starts_with("androidx.compose.material.icons.") && !imp.starts_with("androidx.compose.material.icons.filled.")
                && imp != "androidx.compose.material.icons.Icons";
            if !allowed {
                r.fixes.push(format!("Removed import of a library the project does not include: {imp}"));
            } else if wrong_icons {
                r.fixes.push(format!("Removed icon import outside the core icon set: {imp}"));
            } else if !header.contains(&format!("import {imp}\n")) && !extra_imports.contains(&imp)
                && !imp.rsplit_once('.').map(|(pre, _)| header.contains(&format!("import {pre}.*\n"))).unwrap_or(false) {
                // filled icons are covered by the wildcard
                if !imp.starts_with("androidx.compose.material.icons.filled.") {
                    extra_imports.push(imp);
                }
            }
            continue;
        }
        body.push_str(line);
        body.push('\n');
    }
    code = body.trim().to_string() + "\n";

    // 2. icons
    let icon_re = Regex::new(r"Icons\.(?:AutoMirrored\.)?(Default|Filled|Outlined|Rounded|Sharp|TwoTone)\.([A-Za-z0-9_]+)").unwrap();
    let mut replaced = vec![];
    code = icon_re.replace_all(&code, |c: &regex::Captures| {
        let name = &c[2];
        if is_core_icon(name) {
            format!("Icons.Filled.{name}")
        } else {
            let alt = closest_core_icon(name);
            replaced.push(format!("{name}→{alt}"));
            format!("Icons.Filled.{alt}")
        }
    }).to_string();
    if !replaced.is_empty() {
        replaced.sort();
        replaced.dedup();
        r.fixes.push(format!("Replaced icons that are not in material-icons-core: {}", replaced.join(", ")));
    }

    // 3. duplicate declarations of generated classes
    let mut generated: Vec<String> = spec.entities.iter().flat_map(|e| vec![e.name.clone(), format!("{}Repository", e.name)]).collect();
    generated.extend(["AppData", "Routes", "AppNavigator", "AppSettings", "AuthStore", "AppTokens", "Formatters"].map(String::from));
    for g in &generated {
        let re = Regex::new(&format!(r"(?m)^(?:@[^\n]*\n)*\s*(?:data\s+|enum\s+|sealed\s+|private\s+|internal\s+)*(?:class|object|interface)\s+{}\b", regex::escape(g))).unwrap();
        while let Some((a, b)) = top_level_decl_range(&code, &re) {
            code.replace_range(a..b, "");
            r.fixes.push(format!("Removed a duplicate declaration of {g} (it already exists in the generated project)."));
        }
    }
    for comp in ["AppCard", "AppButton", "AppScreen", "StatCard", "EmptyState", "SectionHeader", "SimpleBarChart", "SearchField", "ConfirmDialog", "NumberField", "ProgressRow", "pickDate"] {
        let re = Regex::new(&format!(r"(?m)^(?:@[^\n]*\n)*\s*(?:private\s+|internal\s+)?fun\s+{comp}\s*\(")).unwrap();
        if let Some((a, b)) = top_level_decl_range(&code, &re) {
            code.replace_range(a..b, "");
            r.fixes.push(format!("Removed a duplicate definition of {comp} (use the shared component)."));
        }
    }

    // 4. function name and signature
    let want = format!("{}Screen", screen.id);
    let fn_re = Regex::new(&format!(r"fun\s+{}\s*\(", regex::escape(&want))).unwrap();
    if !fn_re.is_match(&code) {
        // Prefer a composable whose name mentions "Screen", otherwise the first public composable.
        let named = Regex::new(r"@Composable\s*\n?\s*fun\s+([A-Z][A-Za-z0-9_]*Screen[A-Za-z0-9_]*)\s*\(").unwrap();
        let first = Regex::new(r"(?m)^@Composable\s*\n?\s*fun\s+([A-Z][A-Za-z0-9_]*)\s*\(").unwrap();
        if let Some(c) = named.captures(&code).or_else(|| first.captures(&code)) {
            let c = [c.get(0).unwrap().as_str().to_string(), String::new(), c[1].to_string()];
            let old = c[2].to_string();
            code = code.replacen(&format!("fun {old}("), &format!("fun {want}("), 1).replacen(&format!("fun {old} ("), &format!("fun {want}("), 1);
            r.fixes.push(format!("Renamed {old} to {want}."));
        } else {
            r.problems.push(format!("The file must define `@Composable fun {want}(nav: AppNavigator, itemId: Long = -1L)`."));
        }
    }
    let sig_only_nav = Regex::new(&format!(r"fun\s+{}\s*\(\s*nav\s*:\s*AppNavigator\s*,?\s*\)", regex::escape(&want))).unwrap();
    if sig_only_nav.is_match(&code) {
        code = sig_only_nav.replace(&code, format!("fun {want}(nav: AppNavigator, itemId: Long = -1L)").as_str()).to_string();
        r.fixes.push("Added the missing itemId parameter to the screen function.".into());
    }
    let sig_re = Regex::new(&format!(r"fun\s+{}\s*\(([^)]*)\)", regex::escape(&want))).unwrap();
    if let Some(c) = sig_re.captures(&code) {
        let params = c[1].to_string();
        if !params.contains("AppNavigator") || !params.contains("itemId") {
            r.problems.push(format!("Wrong parameters for {want}: it must be exactly ({want}(nav: AppNavigator, itemId: Long = -1L)), found ({params})."));
        }
    }
    if !code.contains("@Composable") {
        r.problems.push("The screen function must be annotated with @Composable.".into());
    }
    if code.contains("ExperimentalMaterial3Api") && !code.contains("@OptIn(ExperimentalMaterial3Api::class)") {
        // Using experimental APIs without opting in is a compile error; opt in on the screen function.
        code = code.replacen("@Composable\nfun ", "@OptIn(ExperimentalMaterial3Api::class)\n@Composable\nfun ", 1);
    }
    if !code.contains("@OptIn(ExperimentalMaterial3Api::class)") {
        // TopAppBar, FilterChip, DatePicker… are experimental in some versions: opting in is harmless.
        if let Some(pos) = code.find(&format!("fun {want}(")) {
            let line_start = code[..pos].rfind('\n').map(|x| x + 1).unwrap_or(0);
            let before = &code[..line_start];
            let ann_start = before.trim_end().rfind("@Composable").filter(|p| before[*p..].trim() == "@Composable").unwrap_or(line_start);
            code.insert_str(ann_start, "@OptIn(ExperimentalMaterial3Api::class)\n");
        }
    }

    // 5. balance
    let (curly, paren) = brace_balance(&code);
    if curly != 0 { r.problems.push(format!("Unbalanced braces: {} {}.", curly.abs(), if curly > 0 { "'}' missing" } else { "extra '}'" })); }
    if paren != 0 { r.problems.push(format!("Unbalanced parentheses: {} {}.", paren.abs(), if paren > 0 { "')' missing" } else { "extra ')'" })); }

    // 6. unimplemented markers
    let stripped_lower = code.to_lowercase();
    for (needle, what) in [("todo(", "TODO() call"), ("notimplementederror", "NotImplementedError"), ("// todo", "TODO comment"),
        ("implement later", "'implement later'"), ("placeholder", "placeholder"), ("not implemented", "'not implemented'")] {
        if stripped_lower.contains(needle) { r.incomplete.push(format!("Contains {what}")); }
    }
    if code.trim().len() < 120 { r.problems.push("The screen is (almost) empty.".into()); }

    // 7. assemble
    let mut out = format!("package {pkg}.ui.screens\n\n{header}");
    for i in &extra_imports { out.push_str(&format!("import {i}\n")); }
    out.push('\n');
    out.push_str(&code);
    r.code = out;
    r
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::android::spec::{normalize, UserConfig};
    use serde_json::json;

    fn spec() -> AppSpec {
        normalize(&json!({"package": "com.x.app", "entities": [{"name": "Task", "fields": ["title"]}],
            "screens": [{"id": "Home", "kind": "dashboard"}]}), &UserConfig::default(), "").0
    }

    #[test]
    fn repairs_common_mistakes() {
        let s = spec();
        let raw = "```kotlin\npackage wrong\nimport coil.compose.AsyncImage\nimport androidx.compose.material.icons.outlined.Star\nimport androidx.compose.material3.Text\n\ndata class Task(val id: Long, val title: String) {\n  fun x() {}\n}\n\n@Composable\nfun HomeScreenView(nav: AppNavigator) {\n  Icon(Icons.Outlined.FitnessCenter, null)\n  Text(\"{ not a brace\")\n}\n";
        let raw = crate::ai::extract_code(raw, "kotlin");
        let r = check_screen(&s, s.screen("Home").unwrap(), &raw);
        assert!(r.code.starts_with("package com.x.app.ui.screens\n"));
        assert!(!r.code.contains("coil"));
        assert!(!r.code.contains("data class Task"), "{}", r.code);
        assert!(r.code.contains("fun HomeScreen(nav: AppNavigator, itemId: Long = -1L)"), "{}", r.code);
        assert!(r.code.contains("Icons.Filled.Favorite"));
        assert!(r.code.contains("@OptIn(ExperimentalMaterial3Api::class)\n@Composable\nfun HomeScreen"), "{}", r.code);
        assert!(r.problems.is_empty(), "{:?}", r.problems);
    }

    #[test]
    fn detects_unbalanced_and_todo() {
        let s = spec();
        let r = check_screen(&s, s.screen("Home").unwrap(), "@Composable\nfun HomeScreen(nav: AppNavigator, itemId: Long = -1L) {\n  // TODO implement the chart here please later on\n  Column {\n    Text(\"x\")\n  \n}\n");
        assert!(r.problems.iter().any(|p| p.contains("braces")));
        assert!(!r.incomplete.is_empty());
    }

    #[test]
    fn baselines_pass_the_checker() {
        let s = crate::android::scaffold::tests_support::sample();
        for sc in &s.screens {
            let code = crate::android::generic::baseline_screen(&s, sc);
            let r = check_screen(&s, sc, &code);
            assert!(r.problems.is_empty(), "{}: {:?}", sc.id, r.problems);
            assert_eq!(brace_balance(&code), (0, 0), "{}", sc.id);
        }
    }
}
