//! Reliability checks of a generated project, before and after the build.
//!
//! * **Navigation**: every screen of the spec has its file and function and is registered in the navigation;
//!   every `Routes.X` used in code exists; every screen can be reached from the start screen.
//! * **Resources**: every `R.string/drawable/color/mipmap.x` used in Kotlin and every `@string/…` in the manifest exists.
//! * **Manifest**: launcher activity, application label and theme are present; namespace matches the package.
//! * **Runtime risks**: patterns that compile but often crash (`!!`, `.first()` on lists that may be empty, parsing
//!   user input with `toInt()`, dividing by a list size without an empty check, network code without the
//!   INTERNET permission, blocking the UI thread). These are *likely* problems found by reading the code — they are
//!   reported as such and are never presented as device testing.
use crate::android::scaffold::{screen_file, src_root};
use crate::android::spec::AppSpec;
use crate::pipeline::apk::{ApkInfo, Check};
use regex::Regex;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
pub struct Risk {
    pub file: String,
    pub screen: String,
    pub line: usize,
    pub kind: String,
    /// Technical description
    pub detail: String,
    /// For the user
    pub plain: String,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ProjectReport {
    pub checks: Vec<Check>,
    pub risks: Vec<Risk>,
    pub unreachable: Vec<String>,
}

impl ProjectReport {
    pub fn has_failures(&self) -> bool { self.checks.iter().any(|c| c.status == "failed") }
}

fn ck(name: &str, status: &str, detail: impl Into<String>) -> Check {
    Check { name: name.into(), status: status.into(), detail: detail.into() }
}

fn read(dir: &Path, rel: &str) -> String { std::fs::read_to_string(dir.join(rel)).unwrap_or_default() }

pub fn check_project(dir: &Path, spec: &AppSpec) -> ProjectReport {
    let mut r = ProjectReport::default();
    let root = src_root(spec);
    let clean = |s: &str| crate::android::kotlin_check::strip_strings_and_comments(s);

    // ---- screens + navigation registration
    let nav = read(dir, &format!("{root}/navigation/Navigation.kt"));
    let mut missing = vec![];
    let mut code_by_screen: BTreeMap<String, String> = BTreeMap::new();
    for s in &spec.screens {
        let code = read(dir, &screen_file(spec, &s.id));
        if code.is_empty() || !code.contains(&format!("fun {}Screen(", s.id)) { missing.push(format!("{}Screen", s.id)); }
        if !nav.contains(&format!("{}Screen(nav,", s.id)) || !nav.contains(&format!("const val {0} = \"{0}\"", s.id)) {
            missing.push(format!("navigation entry for {}", s.id));
        }
        code_by_screen.insert(s.id.clone(), clean(&code));
    }
    r.checks.push(if missing.is_empty() {
        ck("Every screen exists and is registered in the navigation", "passed", format!("{} screens", spec.screens.len()))
    } else { ck("Every screen exists and is registered in the navigation", "failed", missing.join(", ")) });

    // ---- routes used in code exist
    let route_re = Regex::new(r"Routes\.(\w+)").unwrap();
    let mut unknown = BTreeSet::new();
    for (id, code) in &code_by_screen {
        for c in route_re.captures_iter(code) {
            let target = &c[1];
            if target != "Home" && target != "Start" && spec.screen(target).is_none() { unknown.insert(format!("{id} → {target}")); }
        }
    }
    r.checks.push(if unknown.is_empty() { ck("Navigation only uses existing screens", "passed", "") }
        else { ck("Navigation only uses existing screens", "failed", unknown.into_iter().collect::<Vec<_>>().join(", ")) });

    // ---- reachability from the start screen
    let call_re = Regex::new(r"nav\.(open|openTop|replaceAll)\(\s*Routes\.(\w+)").unwrap();
    let home = nav.lines().find(|l| l.contains("const val Home =")).and_then(|l| l.split('=').nth(1)).map(|x| x.trim().to_string()).unwrap_or_default();
    let mut edges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let bottom: Vec<String> = spec.bottom_nav().iter().map(|s| s.id.clone()).collect();
    for (id, code) in &code_by_screen {
        let e = edges.entry(id.clone()).or_default();
        for c in call_re.captures_iter(code) {
            let t = match &c[2] { "Home" => home.clone(), "Start" => spec.start_screen.clone(), x => x.to_string() };
            e.insert(t);
        }
        if bottom.contains(id) { e.extend(bottom.iter().cloned()); }
    }
    let mut seen = BTreeSet::new();
    let mut q = VecDeque::from([spec.start_screen.clone()]);
    while let Some(n) = q.pop_front() {
        if !seen.insert(n.clone()) { continue; }
        for t in edges.get(&n).cloned().unwrap_or_default() { q.push_back(t); }
    }
    r.unreachable = spec.screens.iter().filter(|s| !seen.contains(&s.id)).map(|s| s.title.clone()).collect();
    r.checks.push(if r.unreachable.is_empty() { ck("Every screen can be reached from the start screen", "passed", format!("start: {}", spec.start_screen)) }
        else { ck("Every screen can be reached from the start screen", "warning", format!("not reachable: {}", r.unreachable.join(", "))) });

    // ---- resources
    let res = dir.join("app/src/main/res");
    let mut names: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    if let Ok(rd) = std::fs::read_dir(&res) {
        for d in rd.flatten() {
            let folder = d.file_name().to_string_lossy().to_string();
            let kind = folder.split('-').next().unwrap_or("").to_string();
            for f in std::fs::read_dir(d.path()).into_iter().flatten().flatten() {
                let n = f.file_name().to_string_lossy().to_string();
                let stem = n.split('.').next().unwrap_or("").to_string();
                match kind.as_str() {
                    "drawable" => { names.entry("drawable").or_default().insert(stem); }
                    "mipmap" => { names.entry("mipmap").or_default().insert(stem); }
                    "values" => {
                        let text = std::fs::read_to_string(f.path()).unwrap_or_default();
                        for (tag, k) in [("string", "string"), ("color", "color"), ("style", "style")] {
                            let re = Regex::new(&format!(r#"<{tag}\s+name="([^"]+)""#)).unwrap();
                            for c in re.captures_iter(&text) { names.entry(k).or_default().insert(c[1].replace('.', "_")); }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    let mut missing_res = BTreeSet::new();
    let kt_res = Regex::new(r"\bR\.(string|drawable|color|mipmap)\.(\w+)").unwrap();
    for e in walkdir::WalkDir::new(dir.join(&root)).into_iter().flatten().filter(|e| e.path().extension().map(|x| x == "kt").unwrap_or(false)) {
        let code = std::fs::read_to_string(e.path()).unwrap_or_default();
        for c in kt_res.captures_iter(&code) {
            if !names.get(&c[1]).map(|s| s.contains(&c[2])).unwrap_or(false) { missing_res.insert(format!("R.{}.{}", &c[1], &c[2])); }
        }
    }
    let manifest = read(dir, "app/src/main/AndroidManifest.xml");
    let xml_res = Regex::new(r"@(string|drawable|color|mipmap|style)/([\w.]+)").unwrap();
    for c in xml_res.captures_iter(&manifest) {
        let n = c[2].replace('.', "_");
        if !names.get(&c[1]).map(|s| s.contains(&n)).unwrap_or(false) { missing_res.insert(format!("@{}/{}", &c[1], &c[2])); }
    }
    r.checks.push(if missing_res.is_empty() { ck("All referenced resources exist", "passed", "") }
        else { ck("All referenced resources exist", "failed", missing_res.into_iter().collect::<Vec<_>>().join(", ")) });

    // ---- manifest
    let mut mf = vec![];
    if !manifest.contains("android.intent.action.MAIN") || !manifest.contains("android.intent.category.LAUNCHER") { mf.push("no launcher activity"); }
    if !manifest.contains("android:label=") { mf.push("no application label"); }
    if !manifest.contains("android:theme=") { mf.push("no theme"); }
    let gradle = read(dir, "app/build.gradle.kts");
    if !gradle.contains(&format!("namespace = \"{}\"", spec.package)) || !gradle.contains(&format!("applicationId = \"{}\"", spec.package)) { mf.push("package name differs from the specification"); }
    r.checks.push(if mf.is_empty() { ck("Manifest and package name are complete", "passed", spec.package.clone()) }
        else { ck("Manifest and package name are complete", "failed", mf.join(", ")) });

    // ---- runtime risks
    let uses_internet = spec.permissions.iter().any(|p| p.ends_with("INTERNET"));
    for s in &spec.screens {
        let rel = screen_file(spec, &s.id);
        let raw = read(dir, &rel);
        let code = clean(&raw);
        r.risks.extend(runtime_risks(&rel, &s.title, &code, uses_internet));
    }
    r.checks.push(if r.risks.is_empty() { ck("No common crash patterns found in the code", "passed", "static scan, not a device test") }
        else { ck("No common crash patterns found in the code", "warning", format!("{} possible problem(s) — static scan, not a device test", r.risks.len())) });
    r
}

pub fn runtime_risks(file: &str, screen: &str, code: &str, uses_internet: bool) -> Vec<Risk> {
    let mut out = vec![];
    let guarded_empty = code.contains("isEmpty()") || code.contains("isNotEmpty()") || code.contains("ifEmpty");
    // names of text state: var x by remember { mutableStateOf(... "") }
    let string_vars: BTreeSet<String> = Regex::new(r#"var\s+(\w+)\s+by\s+remember[^{\n]*\{\s*mutableStateOf\([^\n]*""\s*\)"#).unwrap()
        .captures_iter(code).map(|c| c[1].to_string()).collect();
    let rules: Vec<(&str, Regex, bool, &str, &str)> = vec![
        ("force-unwrap", Regex::new(r"!!").unwrap(), true, "`!!` crashes the app when the value is missing",
            "can crash when some information is missing"),
        ("first-on-list", Regex::new(r"\.(first|last)\(\)").unwrap(), !guarded_empty, "`.first()`/`.last()` crash on an empty list",
            "can crash when a list is still empty"),
        ("unsafe-parse", Regex::new(r"\.(toInt|toLong|toDouble|toFloat)\(\)").unwrap(), true, "parsing text with toInt()/toDouble() crashes on invalid input",
            "can crash when someone types something that is not a number"),
        ("divide-by-size", Regex::new(r"/\s*\w+(\.\w+)*\.size\b").unwrap(), !guarded_empty, "division by a list size without an empty check",
            "can show wrong numbers or crash when there is no data yet"),
        ("blocking-ui", Regex::new(r"Thread\.sleep|runBlocking").unwrap(), true, "blocking call on the UI thread freezes the app",
            "can freeze the app for a moment"),
    ];
    for (kind, re, active, detail, plain) in rules {
        if !active { continue; }
        for m in re.find_iter(code) {
            let line = code[..m.start()].matches('\n').count() + 1;
            // Only flag parsing of text: the receiver must be a String state variable declared in this file.
            if kind == "unsafe-parse" {
                let before = &code[..m.start()];
                let recv: String = before.chars().rev().take_while(|c| c.is_alphanumeric() || *c == '_').collect::<String>().chars().rev().collect();
                if !string_vars.contains(&recv) { continue; }
            }
            out.push(Risk { file: file.into(), screen: screen.into(), line, kind: kind.into(), detail: detail.into(), plain: format!("The “{screen}” screen {plain}.") });
            if out.iter().filter(|r| r.kind == kind).count() >= 3 { break; }
        }
    }
    if !uses_internet && Regex::new(r"java\.net\.|HttpURLConnection|URL\(").unwrap().is_match(code) {
        out.push(Risk { file: file.into(), screen: screen.into(), line: 0, kind: "no-internet-permission".into(),
            detail: "network code without the INTERNET permission".into(), plain: format!("The “{screen}” screen tries to use the internet, but the app is not allowed to.") });
    }
    out
}

/// After the build: compare what aapt2 read from the APK with the specification.
pub fn check_apk_against_spec(info: &ApkInfo, spec: &AppSpec) -> Vec<Check> {
    let mut v = vec![];
    if !info.label.is_empty() {
        v.push(if info.label == spec.name { ck("App name in the APK matches", "passed", info.label.clone()) }
            else { ck("App name in the APK matches", "failed", format!("expected “{}”, found “{}”", spec.name, info.label)) });
    }
    if !info.min_sdk.is_empty() {
        let ok = info.min_sdk == spec.min_sdk.to_string() && info.target_sdk == spec.target_sdk.to_string();
        v.push(ck("Android versions in the APK match", if ok { "passed" } else { "failed" },
            format!("minSdk {} (expected {}), targetSdk {} (expected {})", info.min_sdk, spec.min_sdk, info.target_sdk, spec.target_sdk)));
    } else {
        v.push(ck("Android versions in the APK match", "skipped", "the Android tools did not report the versions"));
    }
    v
}

/// The highest level of assurance actually reached.
#[derive(Debug, Clone, Serialize)]
pub struct QualityLevel {
    /// not-built | compiled | verified | unit-tested | launched
    pub level: String,
    pub title: String,
    pub explanation: String,
}

pub fn quality_level(compiled: bool, verified: bool, unit_tests: Option<bool>, launched: Option<bool>) -> QualityLevel {
    let (level, title, explanation) = if launched == Some(true) {
        ("launched", "Started on a real device", "The app was installed and started on a phone or emulator and kept running without crashing. Use it yourself to check every feature.")
    } else if verified && unit_tests == Some(true) {
        ("unit-tested", "Built, verified and unit-tested", "The app file is a valid, installable Android app and its automatic tests passed. It has not been started on a device yet.")
    } else if verified {
        ("verified", "Built and verified", "The app file is a valid, installable Android app. It has not been started on a device yet — install it to try it.")
    } else if compiled {
        ("compiled", "Built, but not verified", "The code was compiled, but the app file could not be confirmed as a valid Android app.")
    } else {
        ("not-built", "Not built", "No app file was produced.")
    };
    QualityLevel { level: level.into(), title: title.into(), explanation: explanation.into() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::android::scaffold::write_project;

    fn project() -> (tempfile::TempDir, AppSpec) {
        let d = tempfile::tempdir().unwrap();
        let tpl = d.path().join("tpl");
        std::fs::create_dir_all(&tpl).unwrap();
        std::fs::write(tpl.join("gradlew"), "#!/bin/sh\n").unwrap();
        let spec = crate::android::templates::spec("todo", "", "").unwrap();
        write_project(&d.path().join("p"), &spec, Path::new("/sdk"), &tpl, true).unwrap();
        (d, spec)
    }

    #[test]
    fn generated_template_passes() {
        let (d, spec) = project();
        let r = check_project(&d.path().join("p"), &spec);
        for c in &r.checks { assert_ne!(c.status, "failed", "{}: {}", c.name, c.detail); }
        assert!(r.unreachable.is_empty(), "{:?}", r.unreachable);
        assert!(r.risks.is_empty(), "{:?}", r.risks);
    }

    #[test]
    fn every_template_passes_all_checks() {
        let d = tempfile::tempdir().unwrap();
        let tpl = d.path().join("tpl");
        std::fs::create_dir_all(&tpl).unwrap();
        std::fs::write(tpl.join("gradlew"), "#!/bin/sh\n").unwrap();
        for t in crate::android::templates::list() {
            let spec = crate::android::templates::spec(t.id, "", "").unwrap();
            let p = d.path().join(t.id);
            write_project(&p, &spec, Path::new("/sdk"), &tpl, true).unwrap();
            let r = check_project(&p, &spec);
            for c in &r.checks { assert_eq!(c.status, "passed", "{}: {}: {}", t.id, c.name, c.detail); }
        }
    }

    #[test]
    fn finds_broken_navigation_resources_and_risks() {
        let (d, spec) = project();
        let p = d.path().join("p");
        let f = p.join(screen_file(&spec, "Tasks"));
        let code = std::fs::read_to_string(&f).unwrap()
            .replace("nav.open(Routes.TaskEdit)", "nav.open(Routes.Ghost)")
            .replace("val items by", "val label = stringResource(R.string.missing_text)\n    val first = AppData.tasks.all().first()\n    val n = query.toInt()\n    val items by");
        std::fs::write(&f, code).unwrap();
        let r = check_project(&p, &spec);
        let get = |n: &str| r.checks.iter().find(|c| c.name.starts_with(n)).unwrap().clone();
        assert_eq!(get("Navigation only uses").status, "failed");
        assert_eq!(get("All referenced resources").status, "failed");
        assert!(r.risks.iter().any(|x| x.kind == "unsafe-parse"));
        assert!(r.risks.iter().all(|x| !x.plain.contains("toInt")));
    }

    #[test]
    fn quality_levels() {
        assert_eq!(quality_level(true, true, None, None).level, "verified");
        assert_eq!(quality_level(true, true, Some(true), None).level, "unit-tested");
        assert_eq!(quality_level(true, false, None, None).level, "compiled");
        assert_eq!(quality_level(true, true, Some(true), Some(true)).level, "launched");
    }
}
