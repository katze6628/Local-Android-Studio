//! Headless command line, using exactly the same engine as the desktop app.
//!
//!   local-android-studio cli template <id> [--name NAME] [--package PKG] [--build debug|release|bundle] [--config CFG]
//!   local-android-studio cli generate "<prompt>" [--build debug] [--config CFG]  (needs a configured local AI model)
//!   local-android-studio cli config [CFG]                                (show the catalogue, or check a configuration)
//!   local-android-studio cli build <project-id-or-dir> [--build debug]
//!   local-android-studio cli modify <project-id-or-dir> "<request>"     (AI change, then rebuild)
//!   local-android-studio cli benchmark <model> [--with-build]            (measure a local model)
//!   local-android-studio cli validate <file.apk> <package>   (validity + privacy audit: permissions, trackers, hash)
//!   local-android-studio cli templates
//!   local-android-studio cli check
//!
//! Options for AI commands: --model NAME (e.g. qwen2.5-coder:14b), --provider ollama|lmstudio|openai.
//! CFG (App Configuration Studio): a profile name ("Recommended", "Structured (MVVM)", a saved profile) and/or
//! comma-separated key=value pairs, e.g. "architecture=mvvm,navigation=drawer,min_sdk=26,ui_tests=false".
//!
//! Progress goes to stderr, the final report as JSON to stdout. The exit code is 0 only when a valid,
//! verified APK was produced (or the check passed).
use crate::android::{spec::UserConfig, templates};
use crate::config;
use crate::db::Db;
use crate::pipeline::{edit::load_spec, Engine, Event};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

/// Parse a --config value: optional profile name, then key=value overrides. Refuses invalid configurations.
fn parse_config(v: &str, db: Option<&Db>) -> Result<crate::android::techconfig::TechConfig, String> {
    use crate::android::techconfig as tc;
    let mut base = serde_json::to_value(tc::TechConfig::default()).unwrap();
    let mut pairs = vec![];
    for part in v.split(',').map(str::trim).filter(|p| !p.is_empty()) {
        if let Some((k, val)) = part.split_once('=') { pairs.push((k.trim().to_string(), val.trim().to_string())); continue; }
        if let Some((_, _, c)) = tc::builtin_profiles().into_iter().find(|(n, _, _)| n.eq_ignore_ascii_case(part)) {
            base = serde_json::to_value(c).unwrap();
        } else if let Some(p) = db.and_then(|d| d.profile_by_name(part).ok().flatten()) {
            base = p["config"].clone();
        } else {
            return Err(format!("unknown profile '{part}'"));
        }
    }
    for (k, val) in pairs {
        let Some(slot) = base.get_mut(&k) else { return Err(format!("unknown setting '{k}'")) };
        *slot = match slot {
            serde_json::Value::Bool(_) => serde_json::Value::Bool(matches!(val.as_str(), "true" | "yes" | "on" | "1")),
            serde_json::Value::Number(_) => serde_json::json!(val.parse::<u32>().map_err(|_| format!("{k} must be a number"))?),
            _ => serde_json::Value::String(val),
        };
    }
    let mut c: tc::TechConfig = serde_json::from_value(base).map_err(|e| e.to_string())?;
    c.mode = "advanced".into();
    let issues = tc::check(&c, 0, crate::android::versions::TARGET_SDK);
    for i in &issues { eprintln!("[{}] {}", i.level, i.message); }
    if tc::has_errors(&issues) { return Err("the configuration is not valid (see above)".into()); }
    Ok(c)
}

fn arg(args: &[String], name: &str) -> Option<String> {
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1).cloned())
}

/// Settings for this run: `--model` / `--provider` override the saved choice; with no model chosen and
/// exactly one installed Ollama model, that model is used.
async fn settings_for(args: &[String]) -> config::Settings {
    let mut s = config::load();
    if let Some(p) = arg(args, "--provider") { s.provider = p; }
    if let Some(m) = arg(args, "--model") {
        s.model = m;
    } else if s.model.trim().is_empty() && s.provider == "ollama" {
        if let Ok(models) = crate::ai::ollama::list(&s.ollama_url).await {
            if models.len() == 1 {
                eprintln!("No model selected; using the only installed model: {}", models[0].name);
                s.model = models[0].name.clone();
            } else if !models.is_empty() {
                eprintln!("No model selected. Installed models: {}", models.iter().map(|m| m.name.as_str()).collect::<Vec<_>>().join(", "));
                eprintln!("Choose one with --model NAME, or in the app under 'AI Models' › Use.");
            }
        }
    }
    s
}

fn engine_with(settings: config::Settings) -> Engine {
    let db = Arc::new(Db::open_default().unwrap_or_else(|e| { eprintln!("database: {e}"); std::process::exit(2) }));
    let _ = std::fs::create_dir_all(&settings.projects_dir);
    let _ = std::fs::create_dir_all(&settings.builds_dir);
    let quiet_build = std::env::var("LAS_QUIET").is_ok();
    Engine {
        settings,
        db,
        emit: Arc::new(move |e: Event| match e.kind.as_str() {
            "stage" => eprintln!("[{:<14}] {:<8} {}", e.stage, e.status, e.message),
            "notice" => eprintln!("[{:<14}] warning  {}", e.stage, e.message),
            "log" if !quiet_build || !e.message.starts_with('>') => eprintln!("    {}", e.message),
            _ => {}
        }),
        job: "cli".into(),
        cancel: Arc::new(AtomicBool::new(false)),
    }
}

fn resolve_project(eng: &Engine, target: &str) -> Option<(String, PathBuf)> {
    if let Ok(Some(p)) = eng.db.project(target) { return Some((p.id, PathBuf::from(p.path))); }
    let d = PathBuf::from(target);
    let d = d.canonicalize().unwrap_or(d);
    eng.db.projects().ok()?.into_iter().find(|p| PathBuf::from(&p.path).canonicalize().map(|x| x == d).unwrap_or(false)).map(|p| (p.id.clone(), PathBuf::from(p.path)))
}

fn finish(report: serde_json::Value, ok: bool) -> i32 {
    println!("{}", serde_json::to_string_pretty(&report).unwrap_or_default());
    if ok { 0 } else { 1 }
}

pub fn main(args: Vec<String>) -> i32 {
    let rt = tokio::runtime::Builder::new_multi_thread().enable_all().build().expect("runtime");
    rt.block_on(async move {
        let cmd = args.first().map(String::as_str).unwrap_or("");
        let build_type = arg(&args, "--build").unwrap_or_else(|| "debug".into());
        match cmd {
            "config" => {
                use crate::android::techconfig as tc;
                match args.get(1).filter(|a| !a.starts_with("--")) {
                    None => {
                        for c in tc::catalog() {
                            println!("{} ({})", c.label, c.key);
                            for o in c.options { println!("  {:<12} {:<28} {}", o.id, o.label, if o.status == tc::Status::Available { "available" } else { "not available yet" }); }
                        }
                        println!("min_sdk: {}–{}", tc::MIN_SDK_RANGE.0, tc::MIN_SDK_RANGE.1);
                        0
                    }
                    Some(v) => {
                        let db = Db::open_default().ok();
                        match parse_config(v, db.as_ref()) {
                            Ok(c) => { println!("{}", serde_json::to_string_pretty(&c).unwrap()); eprintln!("{}", tc::describe(&c)); 0 }
                            Err(e) => { eprintln!("error: {e}"); 2 }
                        }
                    }
                }
            }
            "templates" => {
                for t in templates::list() { println!("{:<14} {:<18} {}", t.id, t.name, t.description); }
                0
            }
            "template" => {
                let Some(id) = args.get(1) else { eprintln!("usage: cli template <id>"); return 2 };
                let name = arg(&args, "--name").unwrap_or_default();
                let pkg = arg(&args, "--package").unwrap_or_default();
                let eng = engine_with(settings_for(&args).await);
                let tech = match arg(&args, "--config").map(|v| parse_config(&v, Some(&eng.db))) {
                    Some(Err(e)) => { eprintln!("error: {e}"); return 2 }
                    Some(Ok(c)) => Some(c),
                    None => None,
                };
                if let Some(t) = &tech { eprintln!("configuration: {}", crate::android::techconfig::describe(t)); }
                let Some(spec) = templates::spec_with(id, &name, &pkg, tech) else { eprintln!("unknown template {id}"); return 2 };
                match eng.generate(spec, &format!("Template {id}"), None, false, &build_type).await {
                    Ok(r) => { let ok = r.status == "SUCCESS"; finish(serde_json::to_value(r).unwrap(), ok) }
                    Err(e) => { eprintln!("error: {e}"); 1 }
                }
            }
            "generate" => {
                let Some(prompt) = args.get(1) else { eprintln!("usage: cli generate \"<prompt>\""); return 2 };
                let eng = engine_with(settings_for(&args).await);
                let tech = match arg(&args, "--config").map(|v| parse_config(&v, Some(&eng.db))) {
                    Some(Err(e)) => { eprintln!("error: {e}"); return 2 }
                    Some(Ok(c)) => Some(c),
                    None => None,
                };
                let p = match eng.propose_spec(prompt, &UserConfig { tech, ..Default::default() }).await { Ok(p) => p, Err(e) => { eprintln!("error: {e}"); return 1 } };
                for q in &p.questions { eprintln!("question from the AI (continuing with defaults): {q}"); }
                match eng.generate(p.spec, prompt, None, true, &build_type).await {
                    Ok(r) => { let ok = r.status == "SUCCESS"; finish(serde_json::to_value(r).unwrap(), ok) }
                    Err(e) => { eprintln!("error: {e}"); 1 }
                }
            }
            "build" => {
                let Some(target) = args.get(1) else { eprintln!("usage: cli build <project-id-or-dir>"); return 2 };
                let eng = engine_with(settings_for(&args).await);
                let Some((id, dir)) = resolve_project(&eng, target) else { eprintln!("unknown project {target}"); return 2 };
                let spec = match load_spec(&dir) { Ok(s) => s, Err(e) => { eprintln!("{e}"); return 2 } };
                match eng.build_and_deliver(&id, &dir, &spec, &build_type, true, HashMap::new(), vec![], vec![]).await {
                    Ok(r) => { let ok = r.status == "SUCCESS"; finish(serde_json::to_value(r).unwrap(), ok) }
                    Err(e) => { eprintln!("error: {e}"); 1 }
                }
            }
            "modify" => {
                let (Some(target), Some(request)) = (args.get(1), args.get(2)) else { eprintln!("usage: cli modify <project-id-or-dir> \"<request>\""); return 2 };
                let eng = engine_with(settings_for(&args).await);
                let Some((id, dir)) = resolve_project(&eng, target) else { eprintln!("unknown project {target}"); return 2 };
                let edit = match eng.modify(&id, request).await { Ok(e) => e, Err(e) => { eprintln!("error: {e}"); return 1 } };
                eprintln!("{}", if edit.summary.is_empty() { &edit.answer } else { &edit.summary });
                for f in &edit.changed_files { eprintln!("  changed {f}"); }
                if edit.changed_files.is_empty() { return finish(serde_json::to_value(&edit).unwrap(), false); }
                let spec = match load_spec(&dir) { Ok(s) => s, Err(e) => { eprintln!("{e}"); return 1 } };
                match eng.build_and_deliver(&id, &dir, &spec, &build_type, true, edit.fallbacks.clone(), edit.screens.clone(), edit.notes.clone()).await {
                    Ok(r) => { let ok = r.status == "SUCCESS"; finish(serde_json::json!({"edit": edit, "build": r}), ok) }
                    Err(e) => { eprintln!("error: {e}"); 1 }
                }
            }
            "benchmark" => {
                let Some(model) = arg(&args, "--model").or_else(|| args.get(1).cloned().filter(|a| !a.starts_with("--"))) else { eprintln!("usage: cli benchmark <model> [--with-build]"); return 2 };
                let eng = engine_with(settings_for(&args).await);
                match eng.benchmark(&model, args.iter().any(|a| a == "--with-build")).await {
                    Ok(r) => {
                        eprintln!("planning {} · compose {} · kotlin {} · problem solving {} · code quality {} · {:.1} tok/s{} · overall {}",
                            r.planning, r.compose, r.kotlin, r.problem_solving, r.code_quality, r.tokens_per_second, if r.tokens_exact { "" } else { " (estimated)" }, r.overall);
                        finish(serde_json::to_value(r).unwrap(), true)
                    }
                    Err(e) => { eprintln!("error: {e}"); 1 }
                }
            }
            "validate" => {
                let (Some(apk), Some(pkg)) = (args.get(1), args.get(2)) else { eprintln!("usage: cli validate <file.apk> <package>"); return 2 };
                let path = PathBuf::from(apk);
                let v = crate::pipeline::apk::validate(&path, pkg, &config::load()).await;
                for c in &v.checks { eprintln!("[{}] {} {}", c.status, c.name, c.detail); }
                // Privacy audit of any APK: permissions it requests and tracker signatures in its code.
                eprintln!("\n-- Privacy audit --");
                if v.info.permissions.is_empty() {
                    eprintln!("[ok] Requests no permissions");
                } else {
                    eprintln!("Permissions requested: {}", v.info.permissions.iter().map(|p| p.trim_start_matches("android.permission.")).collect::<Vec<_>>().join(", "));
                }
                match crate::pipeline::apk::scan_trackers(&path) {
                    Some(t) if t.is_empty() => eprintln!("[ok] No known trackers, ads or Google Play Services"),
                    Some(t) => eprintln!("[warning] Tracker/SDK signatures found: {}", t.join(", ")),
                    None => eprintln!("[skipped] Could not scan the app code for trackers"),
                }
                if let Ok(h) = crate::pipeline::deliver::sha256_file(&path) { eprintln!("SHA-256: {h}"); }
                let ok = v.valid;
                finish(serde_json::json!({"validation": v, "trackers": crate::pipeline::apk::scan_trackers(&path)}), ok)
            }
            "check" => {
                let s = config::load();
                let checks = crate::environment::toolchain_status(&s).await;
                let mut ok = true;
                for c in &checks {
                    eprintln!("[{}] {} — {}", if c.ok { "ok" } else { "missing" }, c.name, c.detail);
                    if !c.ok && !c.name.contains("optional") { ok = false; }
                }
                let providers = crate::ai::detect(&s).await;
                for p in &providers { eprintln!("[{}] {} {}", if p.reachable { "ok" } else { "--" }, p.name, p.url); }
                finish(serde_json::json!({"toolchain": checks, "providers": providers}), ok)
            }
            _ => {
                eprintln!("commands: templates | template <id> | generate \"<prompt>\" | build <project> | modify <project> \"<request>\" | validate <apk> <package> | check");
                2
            }
        }
    })
}
