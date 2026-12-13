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

    // ---- configuration (App Configuration Studio)
    r.checks.push(config_check(dir, spec));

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

/// Screens whose code does not follow the chosen configuration (file, reason). Used to repair AI screens
/// and by `config_check`.
pub fn config_violations(dir: &Path, spec: &AppSpec) -> Vec<(String, String)> {
    let mut v = vec![];
    let t = &spec.tech;
    let vm_re = Regex::new(r"class\s+\w+\s*(\([^)]*\))?\s*:\s*ViewModel\(").unwrap();
    for s in &spec.screens {
        let rel = screen_file(spec, &s.id);
        let code = crate::android::kotlin_check::strip_strings_and_comments(&read(dir, &rel));
        if code.is_empty() { continue; }
        let entity = s.entity.as_deref().and_then(|e| spec.entity(e)).or_else(|| spec.entities.first());
        if t.architecture == "mvvm" && matches!(s.kind.as_str(), "list" | "form" | "detail") {
            if let Some(e) = entity {
                let repo = crate::android::spec::repo_property(&e.name);
                if !code.contains(&format!("{}ViewModel", e.name)) || !code.contains("viewModel()") {
                    v.push((rel.clone(), format!("does not use {}ViewModel (MVVM)", e.name)));
                } else if code.contains(&format!("AppData.{repo}.")) {
                    v.push((rel.clone(), format!("uses AppData.{repo} directly instead of the ViewModel (MVVM)")));
                }
            }
        }
        if t.architecture != "mvvm" && vm_re.is_match(&code) {
            v.push((rel.clone(), "defines a ViewModel although the architecture is 'simple'".into()));
        }
        for (pat, what) in [("NavigationBar(", "its own navigation bar"), ("ModalNavigationDrawer(", "its own drawer"), ("TabRow(", "its own tab row"), ("NavigationRail(", "its own navigation rail")] {
            if code.contains(pat) { v.push((rel.clone(), format!("draws {what}; the app frame provides the navigation"))); }
        }
        if t.storage == "none" {
            for pat in ["filesDir", "openFileOutput", "getSharedPreferences", "RoomDatabase", "SQLiteOpenHelper"] {
                if code.contains(pat) { v.push((rel.clone(), format!("stores data ({pat}) although storage is 'none'"))); }
            }
        }
        if t.no_network {
            for pat in ["HttpURLConnection", "java.net.", "URL(", "Socket(", "okhttp", "WebView(", "openConnection("] {
                if code.contains(pat) { v.push((rel.clone(), format!("contains network code ({pat}) although the app has no internet access"))); break; }
            }
        }
        if t.storage != "none" {
            for pat in ["filesDir", "openFileOutput", "getSharedPreferences", "externalCacheDir", "getExternalFilesDir", "MediaStore"] {
                if code.contains(pat) { v.push((rel.clone(), format!("stores data outside the app's repositories ({pat}), bypassing the configured storage{}", if t.encrypt_data { " and its encryption" } else { "" }))); break; }
            }
        }
        for pat in ["Log.d(", "Log.i(", "Log.v(", "println("] {
            if code.contains(pat) { v.push((rel.clone(), format!("writes to the system log ({pat}); personal data must not end up in logs"))); break; }
        }
        for pat in ["clearFlags(", "FLAG_SECURE", "AppLock.unlock", "AppLock.reset", "AppLock.setPin", "filterTouchesWhenObscured"] {
            if code.contains(pat) { v.push((rel.clone(), format!("changes the app's security settings ({pat})"))); break; }
        }
        if !t.dark_mode && code.contains("setThemeMode(") {
            v.push((rel.clone(), "offers a theme switch although dark mode is off".into()));
        }
    }
    v
}

/// Verifies that the generated project matches the chosen configuration.
pub fn config_check(dir: &Path, spec: &AppSpec) -> Check {
    let t = &spec.tech;
    let root = src_root(spec);
    let pkg_path = spec.package_path();
    let mut bad: Vec<String> = vec![];
    let gradle = read(dir, "app/build.gradle.kts");
    if !gradle.contains(&format!("minSdk = {}", t.min_sdk)) { bad.push(format!("minSdk is not {}", t.min_sdk)); }
    let nav = read(dir, &format!("{root}/navigation/Navigation.kt"));
    let want_nav = if spec.bottom_nav().is_empty() { "none" } else { t.navigation.as_str() };
    if !nav.contains(&format!("const val NAV_STYLE = \"{want_nav}\"")) { bad.push(format!("navigation is not '{want_nav}'")); }
    let vm_dir = dir.join(format!("{root}/ui/viewmodel"));
    if t.architecture == "mvvm" {
        for e in &spec.entities {
            if !vm_dir.join(format!("{}ViewModel.kt", e.name)).exists() { bad.push(format!("{}ViewModel is missing", e.name)); }
        }
        if !gradle.contains("lifecycle-viewmodel-compose") { bad.push("ViewModel library missing".into()); }
    } else if vm_dir.exists() {
        bad.push("ViewModels present although the architecture is 'simple'".into());
    }
    for (rel, reason) in config_violations(dir, spec) {
        bad.push(format!("{}: {reason}", rel.rsplit('/').next().unwrap_or(&rel)));
    }
    let unit = dir.join(format!("app/src/test/java/{pkg_path}/FormattersTest.kt")).exists();
    if unit != t.unit_tests { bad.push(format!("unit tests {}", if t.unit_tests { "missing" } else { "present although turned off" })); }
    let ui = dir.join(format!("app/src/androidTest/java/{pkg_path}/AppUiTest.kt")).exists() && dir.join(format!("app/src/androidTest/java/{pkg_path}/PersistenceTest.kt")).exists();
    let any_ui = dir.join(format!("app/src/androidTest/java/{pkg_path}")).exists();
    if t.ui_tests && !ui { bad.push("UI tests missing".into()); }
    if !t.ui_tests && any_ui { bad.push("UI tests present although turned off".into()); }
    for e in &spec.entities {
        let repo = read(dir, &format!("{root}/data/{}Repository.kt", e.name));
        let want = if t.storage == "none" { "persistent = false" } else { "persistent = true" };
        if !repo.contains(want) { bad.push(format!("{}Repository does not use storage '{}'", e.name, t.storage)); }
    }
    let java = walkdir::WalkDir::new(dir.join("app/src")).into_iter().flatten().any(|e| e.path().extension().map(|x| x == "java").unwrap_or(false));
    if java { bad.push("Java files found (configuration: Kotlin)".into()); }
    if dir.join("app/src/main/res/layout").exists() { bad.push("XML layouts found (configuration: Jetpack Compose)".into()); }
    if !t.dark_mode && spec.theme_mode != "light" { bad.push("theme is not light although dark mode is off".into()); }
    // security & privacy
    let manifest = read(dir, "app/src/main/AndroidManifest.xml");
    if t.no_backup && (!manifest.contains("android:allowBackup=\"false\"") || !dir.join("app/src/main/res/xml/data_extraction_rules.xml").exists()) {
        bad.push("backups are not switched off".into());
    }
    if !t.no_backup && manifest.contains("android:allowBackup=\"false\"") { bad.push("backups are off although allowed".into()); }
    if t.no_network && (manifest.contains("android.permission.INTERNET\" />") || !manifest.contains("android.permission.INTERNET\" tools:node=\"remove\"")) {
        bad.push("the internet permission is not removed".into());
    }
    if spec.tech.storage != "none" {
        let want = if t.encrypt_data { "encrypted = true" } else { "encrypted = false" };
        let want_ret = format!("retentionDays = {}", crate::android::techconfig::retention_days(t));
        for e in &spec.entities {
            let repo = read(dir, &format!("{root}/data/{}Repository.kt", e.name));
            if !repo.contains(want) { bad.push(format!("{}Repository does not match 'encrypted storage: {}'", e.name, t.encrypt_data)); }
            if !repo.contains(&want_ret) { bad.push(format!("{}Repository does not match the clean-up setting", e.name)); }
        }
    }
    let settings_code: String = spec.screens.iter().filter(|s| s.kind == "settings").map(|s| read(dir, &screen_file(spec, &s.id))).collect();
    if t.wipe_button && !settings_code.contains("AppData.eraseAll()") { bad.push("no 'Erase all data' button in the settings".into()); }
    let activity = read(dir, &format!("{root}/MainActivity.kt"));
    if (t.app_lock != "none") != activity.contains("LockGate {") { bad.push(format!("app lock does not match '{}'", t.app_lock)); }
    if t.app_lock != "none" && !activity.contains("AppLock.lock()") { bad.push("the app does not lock when it leaves the screen".into()); }
    if (t.app_lock == "pin_biometric") != gradle.contains("androidx.biometric:biometric") { bad.push("fingerprint unlock library does not match the configuration".into()); }
    if t.block_screenshots != activity.contains("FLAG_SECURE") { bad.push("screenshot blocking does not match the configuration".into()); }
    if t.incognito_keyboard != activity.contains("IncognitoKeyboard {") { bad.push("incognito keyboard does not match the configuration".into()); }
    if t.hardened && (!activity.contains("filterTouchesWhenObscured = true") || !manifest.contains("android:usesCleartextTraffic=\"false\"") || !manifest.contains("android:taskAffinity=\"\"")) {
        bad.push("minimal attack surface is not fully applied".into());
    }
    if t.app_lock != "none" {
        let lock_code = read(dir, &format!("{root}/security/AppLock.kt"));
        if t.wipe_after_failures != lock_code.contains("const val WIPE_AFTER = 10") { bad.push("erase-after-wrong-PINs does not match the configuration".into()); }
        if t.duress_pin != lock_code.contains("const val DURESS_ENABLED = true") { bad.push("duress PIN does not match the configuration".into()); }
        if !settings_code.contains("LockSettings()") && spec.screens.iter().any(|s| s.kind == "settings") { bad.push("the settings screen has no app-lock section".into()); }
    }
    if t.privacy_report && (!dir.join("PRIVACY.md").exists() || !settings_code.contains("\"Privacy\"")) { bad.push("privacy report missing (PRIVACY.md or the settings section)".into()); }
    let summary = crate::android::techconfig::describe(t);
    if bad.is_empty() { ck("Project matches the chosen configuration", "passed", summary) }
    else { ck("Project matches the chosen configuration", "failed", bad.join("; ")) }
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
    v.extend(privacy_checks(info, spec));
    v
}

/// Security and privacy guarantees, checked on the APK itself.
pub fn privacy_checks(info: &ApkInfo, spec: &AppSpec) -> Vec<Check> {
    let t = &spec.tech;
    let mut v = vec![];
    let aapt_ran = !info.package.is_empty();
    if t.no_network {
        let net: Vec<&String> = info.permissions.iter().filter(|p| p.ends_with(".INTERNET") || p.ends_with(".ACCESS_NETWORK_STATE") || p.ends_with(".ACCESS_WIFI_STATE")).collect();
        v.push(if !aapt_ran { ck("No internet access (APK permissions)", "skipped", "the Android tools did not report the permissions") }
            else if net.is_empty() { ck("No internet access (APK permissions)", "passed", if info.permissions.is_empty() { "the app requests no permissions at all".to_string() } else { format!("permissions: {}", info.permissions.join(", ")) }) }
            else { ck("No internet access (APK permissions)", "failed", format!("the APK requests {}", net.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "))) });
    }
    if t.no_backup {
        v.push(match info.allow_backup {
            Some(false) if info.extraction_rules => ck("Not included in backups (APK manifest)", "passed", "allowBackup=false and data extraction rules exclude everything"),
            Some(false) => ck("Not included in backups (APK manifest)", "passed", "allowBackup=false"),
            Some(true) => ck("Not included in backups (APK manifest)", "failed", "allowBackup is true"),
            None => ck("Not included in backups (APK manifest)", "skipped", "the compiled manifest could not be read"),
        });
    }
    v.push(match &info.trackers {
        Some(found) if found.is_empty() => ck("No trackers, ads or Google Play Services (app code scanned)", "passed", format!("{} known signatures checked", crate::pipeline::apk::TRACKER_SIGNATURES.len())),
        Some(found) => ck("No trackers, ads or Google Play Services (app code scanned)", "failed", format!("found: {}", found.join(", "))),
        None => ck("No trackers, ads or Google Play Services (app code scanned)", "skipped", "the app code could not be read"),
    });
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
    fn every_profile_and_template_matches_its_configuration() {
        use crate::android::techconfig::{builtin_profiles, TechConfig};
        let d = tempfile::tempdir().unwrap();
        let tpl = d.path().join("tpl");
        std::fs::create_dir_all(&tpl).unwrap();
        std::fs::write(tpl.join("gradlew"), "#!/bin/sh\n").unwrap();
        let mut configs: Vec<(String, TechConfig)> = builtin_profiles().into_iter().map(|(n, _, c)| (n.to_string(), c)).collect();
        configs.push(("rail+mvvm+memory".into(), TechConfig { architecture: "mvvm".into(), navigation: "rail".into(), storage: "none".into(), min_sdk: 28, dark_mode: false, ..Default::default() }));
        configs.push(("tabs+unit only".into(), TechConfig { navigation: "tabs".into(), ui_tests: false, design: "minimalist".into(), ..Default::default() }));
        for (name, cfg) in &configs {
            for t in crate::android::templates::list() {
                let spec = crate::android::templates::spec_with(t.id, "", "", Some(cfg.clone())).unwrap();
                assert_eq!(&spec.tech.architecture, &cfg.architecture);
                let p = d.path().join(format!("{}-{}", t.id, name.replace(|c: char| !c.is_alphanumeric(), "")));
                write_project(&p, &spec, Path::new("/sdk"), &tpl, true).unwrap();
                let r = check_project(&p, &spec);
                for c in &r.checks { assert_eq!(c.status, "passed", "{name}/{}: {}: {}", t.id, c.name, c.detail); }
                for (rel, code) in crate::android::scaffold::generate(&spec).files.iter().filter(|(n, _)| n.ends_with(".kt")) {
                    assert!(!code.contains("{{"), "{rel}");
                }
            }
        }
    }

    #[test]
    fn configuration_violations_are_found_and_stale_files_removed() {
        use crate::android::techconfig::TechConfig;
        let d = tempfile::tempdir().unwrap();
        let tpl = d.path().join("tpl");
        std::fs::create_dir_all(&tpl).unwrap();
        std::fs::write(tpl.join("gradlew"), "#!/bin/sh\n").unwrap();
        let mvvm = crate::android::templates::spec_with("todo", "", "", Some(TechConfig { architecture: "mvvm".into(), ..Default::default() })).unwrap();
        let p = d.path().join("p");
        write_project(&p, &mvvm, Path::new("/sdk"), &tpl, true).unwrap();
        // an AI screen that ignores MVVM and draws its own navigation bar
        let f = p.join(screen_file(&mvvm, "Tasks"));
        let code = std::fs::read_to_string(&f).unwrap()
            .replace("val vm: TaskViewModel = viewModel()\n", "")
            .replace("vm.items", "AppData.tasks.items")
            .replace("SearchField(", "NavigationBar(modifier = Modifier) { }\n            SearchField(");
        std::fs::write(&f, code).unwrap();
        let v = config_violations(&p, &mvvm);
        assert!(v.iter().any(|(_, r)| r.contains("TaskViewModel")), "{v:?}");
        assert!(v.iter().any(|(_, r)| r.contains("navigation bar")), "{v:?}");
        assert_eq!(config_check(&p, &mvvm).status, "failed");
        // switching back to 'simple' without tests removes ViewModels and tests
        let simple = crate::android::templates::spec_with("todo", "", "", Some(TechConfig { unit_tests: false, ui_tests: false, ..Default::default() })).unwrap();
        write_project(&p, &simple, Path::new("/sdk"), &tpl, true).unwrap();
        let root = crate::android::scaffold::src_root(&simple);
        assert!(!p.join(format!("{root}/ui/viewmodel")).exists());
        assert!(!p.join("app/src/androidTest").join(simple.package_path()).exists());
        assert_eq!(config_check(&p, &simple).status, "passed", "{}", config_check(&p, &simple).detail);
    }

    #[test]
    fn privacy_checks_on_the_apk() {
        let spec = crate::android::templates::spec("todo", "", "").unwrap();
        let mut info = ApkInfo { package: spec.package.clone(), allow_backup: Some(false), extraction_rules: true, trackers: Some(vec![]), ..Default::default() };
        let c = privacy_checks(&info, &spec);
        assert!(c.iter().all(|x| x.status == "passed"), "{c:?}");
        info.permissions = vec!["android.permission.INTERNET".into()];
        info.allow_backup = Some(true);
        info.trackers = Some(vec!["Firebase".into()]);
        let c = privacy_checks(&info, &spec);
        assert_eq!(c.iter().filter(|x| x.status == "failed").count(), 3, "{c:?}");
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
