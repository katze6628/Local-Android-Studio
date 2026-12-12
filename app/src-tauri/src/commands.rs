//! Tauri commands: the only interface between the web frontend and the system.
//! Every path coming from the frontend is checked against the allowed folders.
use crate::ai::{self, catalog, ollama};
use crate::android::{design, designer, spec::{revalidate, AppSpec, UserConfig}, templates, scaffold};
use crate::config::{self, Settings};
use crate::db::Db;
use crate::environment;
use crate::error::{AppError, AppResult};
use crate::pipeline::{device, edit::load_spec, history, signing, Emit, Engine, Event};
use crate::security::{allowed_project_file, inside, safe_write};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, State};

pub struct AppState {
    pub settings: Mutex<Settings>,
    pub db: Arc<Db>,
    pub jobs: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl AppState {
    fn settings(&self) -> Settings { self.settings.lock().unwrap().clone() }
}

fn emitter(app: &AppHandle) -> Emit {
    let app = app.clone();
    Arc::new(move |e: Event| { let _ = app.emit("pipeline", e); })
}

fn new_job(state: &AppState, app: &AppHandle) -> Engine {
    let id = uuid::Uuid::new_v4().to_string();
    let cancel = Arc::new(AtomicBool::new(false));
    state.jobs.lock().unwrap().insert(id.clone(), cancel.clone());
    Engine { settings: state.settings(), db: state.db.clone(), emit: emitter(app), job: id, cancel }
}

/// Run `f` in the background; the result (or error) arrives as a final "result" event.
fn spawn_job<F, Fut, T>(state: &AppState, app: &AppHandle, f: F) -> String
where
    F: FnOnce(Engine) -> Fut + Send + 'static,
    Fut: std::future::Future<Output = AppResult<T>> + Send + 'static,
    T: Serialize,
{
    let eng = new_job(state, app);
    let id = eng.job.clone();
    let app2 = app.clone();
    let emit = eng.emit.clone();
    tauri::async_runtime::spawn(async move {
        let job = eng.job.clone();
        let res = f(eng).await;
        let ev = match res {
            Ok(v) => Event { job: job.clone(), kind: "result".into(), stage: String::new(), status: "ok".into(), message: String::new(), data: serde_json::to_value(v).unwrap_or(Value::Null) },
            Err(e) => {
                let msg = e.to_string();
                let cancelled = msg == "Cancelled";
                Event { job: job.clone(), kind: "result".into(), stage: String::new(), status: if cancelled { "cancelled".into() } else { "error".into() }, message: msg, data: Value::Null }
            }
        };
        emit(ev);
        if let Some(st) = app2.try_state::<AppState>() { st.jobs.lock().unwrap().remove(&job); }
    });
    id
}

use tauri::Manager;

fn allowed_roots(s: &Settings) -> Vec<PathBuf> {
    vec![s.projects_dir.clone(), s.builds_dir.clone(), crate::paths::data_dir()]
}

/// A path the frontend names must be inside the projects, builds or data folder.
fn check_path(s: &Settings, p: &str) -> AppResult<PathBuf> {
    let path = PathBuf::from(p);
    let real = path.canonicalize().map_err(|_| AppError::msg(format!("Not found: {p}")))?;
    if allowed_roots(s).iter().filter_map(|r| r.canonicalize().ok()).any(|r| real.starts_with(&r)) {
        Ok(real)
    } else {
        Err(AppError::Security("This path is outside the projects and builds folders.".into()))
    }
}

fn project_dir(state: &AppState, id: &str) -> AppResult<PathBuf> {
    let row = state.db.project(id)?.ok_or_else(|| AppError::msg("Unknown project"))?;
    Ok(PathBuf::from(row.path))
}

// ------------------------------------------------------------------ settings & system

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> Settings { config::public(&state.settings()) }

#[tauri::command]
pub fn save_settings(state: State<AppState>, mut settings: Settings) -> AppResult<Settings> {
    let old = state.settings();
    if settings.openai_key.starts_with('•') { settings.openai_key = old.openai_key.clone(); }
    settings.retry_limit = settings.retry_limit.min(10);
    config::save(&settings)?;
    *state.settings.lock().unwrap() = settings.clone();
    Ok(config::public(&settings))
}

#[tauri::command]
pub async fn system_info(state: State<'_, AppState>) -> AppResult<environment::SystemInfo> {
    let s = state.settings();
    Ok(tauri::async_runtime::spawn_blocking(move || environment::system_info(&s)).await.map_err(|e| AppError::msg(e.to_string()))?)
}

#[tauri::command]
pub async fn toolchain_status(state: State<'_, AppState>) -> AppResult<Vec<environment::Check>> {
    Ok(environment::toolchain_status(&state.settings()).await)
}

#[tauri::command]
pub async fn dashboard(state: State<'_, AppState>) -> AppResult<Value> {
    let s = state.settings();
    let s2 = s.clone();
    let sys = tauri::async_runtime::spawn_blocking(move || environment::system_info(&s2)).await.map_err(|e| AppError::msg(e.to_string()))?;
    let (providers, tools) = tokio::join!(ai::detect(&s), environment::toolchain_status(&s));
    Ok(json!({
        "stats": state.db.stats()?,
        "projects": state.db.projects()?.into_iter().take(8).collect::<Vec<_>>(),
        "builds": state.db.builds(None, 10)?,
        "providers": providers,
        "active": {"provider": s.provider, "model": s.model},
        "system": sys,
        "toolchain": tools,
        "sdk_licenses": environment::sdk_licenses_accepted(&s.sdk_dir),
        "version": env!("CARGO_PKG_VERSION"),
    }))
}

// ------------------------------------------------------------------ AI

#[tauri::command]
pub async fn ai_detect(state: State<'_, AppState>) -> AppResult<Vec<ai::ProviderStatus>> { Ok(ai::detect(&state.settings()).await) }

#[tauri::command]
pub async fn ai_show(state: State<'_, AppState>, model: String) -> AppResult<ai::ModelInfo> {
    ollama::show(&state.settings().ollama_url, &model).await
}

#[tauri::command]
pub async fn ai_test(state: State<'_, AppState>, provider: String, model: String) -> AppResult<Value> {
    let mut s = state.settings();
    s.provider = provider;
    s.model = model;
    let a = ai::Ai::from_settings(&s, Arc::new(AtomicBool::new(false)))?;
    let t = std::time::Instant::now();
    let msgs = [ai::Message::system("You are a test. Follow the instruction exactly."), ai::Message::user("Reply with exactly: {\"ok\": true}")];
    let answer = a.chat(&msgs, true, None).await?;
    let ms = t.elapsed().as_millis();
    let ok = ai::extract_json(&answer).map(|v| v["ok"] == json!(true)).unwrap_or(false);
    Ok(json!({"ok": ok, "answer": answer.chars().take(400).collect::<String>(), "ms": ms,
        "note": if ok { "The model answered correctly and produced valid JSON." } else { "The model answered, but not with the requested JSON. It may struggle with the structured stages." }}))
}

#[tauri::command]
pub fn set_active_model(state: State<AppState>, provider: String, model: String) -> AppResult<Settings> {
    let mut s = state.settings();
    if !["ollama", "lmstudio", "openai"].contains(&provider.as_str()) { return Err(AppError::msg("Unknown provider")); }
    s.provider = provider;
    s.model = model;
    config::save(&s)?;
    *state.settings.lock().unwrap() = s.clone();
    Ok(config::public(&s))
}

#[tauri::command]
pub async fn ai_recommend(state: State<'_, AppState>) -> AppResult<Vec<catalog::Recommendation>> {
    let s = state.settings();
    let sys = tauri::async_runtime::spawn_blocking(move || {
        let mut sys = sysinfo::System::new();
        sys.refresh_memory();
        (sys.available_memory(), sys.total_memory())
    }).await.map_err(|e| AppError::msg(e.to_string()))?;
    // Ollama stores models in ~/.ollama or /usr/share/ollama: check the home disk.
    let (_, free, _) = environment::disk_for(&crate::paths::home());
    let _ = s;
    Ok(catalog::recommend(sys.0, sys.1, free))
}

#[tauri::command]
pub fn ai_pull(state: State<AppState>, app: AppHandle, name: String) -> AppResult<String> {
    let valid = !name.is_empty() && name.len() < 200 && name.chars().all(|c| c.is_ascii_alphanumeric() || "-_.:/".contains(c));
    if !valid { return Err(AppError::msg("Invalid model name")); }
    let url = state.settings().ollama_url;
    Ok(spawn_job(&state, &app, move |eng| async move {
        let e2 = eng.clone();
        let progress = move |status: &str, done: u64, total: u64| {
            e2.ev("progress", "pull", "running", status, json!({"completed": done, "total": total}));
        };
        ollama::pull(&url, &name, &progress).await?;
        Ok(json!({"model": name}))
    }))
}

#[tauri::command]
pub async fn ai_delete(state: State<'_, AppState>, name: String, confirmed: bool) -> AppResult<()> {
    if !confirmed { return Err(AppError::msg("Removing a model needs confirmation.")); }
    ollama::delete(&state.settings().ollama_url, &name).await
}

#[tauri::command]
pub fn model_stats(state: State<AppState>) -> AppResult<Value> {
    Ok(json!({"real_builds": state.db.model_stats()?, "benchmarks": state.db.benchmarks()?}))
}

// ---- App Configuration Studio

/// Everything the studio needs to render: categories with options (status, pros, cons), built-in profiles,
/// supported minimum SDK range.
#[tauri::command]
pub fn tech_catalog() -> Value {
    use crate::android::techconfig as tc;
    json!({
        "categories": tc::catalog(),
        "min_sdk_range": [tc::MIN_SDK_RANGE.0, tc::MIN_SDK_RANGE.1],
        "recommended": tc::TechConfig::default(),
        "builtin_profiles": tc::builtin_profiles().into_iter().map(|(n, d, c)| json!({"id": format!("builtin:{n}"), "name": n, "description": d, "config": c, "builtin": true})).collect::<Vec<_>>(),
    })
}

/// Check a configuration: errors (block generation), warnings and info.
#[tauri::command]
pub fn tech_check(config: crate::android::techconfig::TechConfig, main_screens: usize, target_sdk: u32) -> Value {
    let issues = crate::android::techconfig::check(&config, main_screens, target_sdk);
    json!({"issues": issues, "ok": !crate::android::techconfig::has_errors(&issues), "summary": crate::android::techconfig::describe(&config)})
}

/// The configuration Beginner Mode chooses, with the reasons.
#[tauri::command]
pub fn tech_beginner(main_screens: usize) -> Value {
    let (c, why) = crate::android::techconfig::beginner(main_screens);
    json!({"config": c, "reasons": why})
}

#[tauri::command]
pub fn tech_profiles(state: State<AppState>) -> AppResult<Vec<Value>> { state.db.profiles() }

#[tauri::command]
pub fn tech_profile_save(state: State<AppState>, name: String, description: String, config: crate::android::techconfig::TechConfig) -> AppResult<String> {
    let name = name.trim();
    if name.is_empty() || name.len() > 60 { return Err(AppError::msg("Give the profile a name (at most 60 characters).")); }
    if name.to_lowercase().starts_with("builtin:") { return Err(AppError::msg("That name is reserved.")); }
    let issues = crate::android::techconfig::check(&config, 0, crate::android::versions::TARGET_SDK);
    if crate::android::techconfig::has_errors(&issues) {
        return Err(AppError::msg(format!("This configuration can't be saved: {}", issues.iter().filter(|i| i.level == "error").map(|i| i.message.as_str()).collect::<Vec<_>>().join(" "))));
    }
    state.db.save_profile(name, description.trim(), &serde_json::to_value(&config).unwrap_or_default())
}

#[tauri::command]
pub fn tech_profile_delete(state: State<AppState>, id: String) -> AppResult<()> { state.db.delete_profile(&id) }

/// Run the benchmark for a model in the background (result: BenchmarkResult).
#[tauri::command]
pub fn benchmark_start(state: State<AppState>, app: AppHandle, model: String, with_build: bool) -> AppResult<String> {
    if model.trim().is_empty() { return Err(AppError::msg("Choose a model to test.")); }
    Ok(spawn_job(&state, &app, move |eng| async move { eng.benchmark(&model, with_build).await }))
}

// ------------------------------------------------------------------ generation

#[tauri::command]
pub fn design_styles() -> Value {
    json!(design::STYLES.iter().map(|(id, name, desc)| json!({"id": id, "name": name, "description": desc, "tokens": design::DesignTokens::preset(id)})).collect::<Vec<_>>())
}

#[tauri::command]
pub fn start_spec(state: State<AppState>, app: AppHandle, prompt: String, config: UserConfig) -> AppResult<String> {
    if prompt.trim().len() < 10 { return Err(AppError::msg("Please describe the app in a bit more detail.")); }
    Ok(spawn_job(&state, &app, move |eng| async move { eng.propose_spec(&prompt, &config).await }))
}

#[tauri::command]
pub fn revalidate_spec(spec: AppSpec) -> Value {
    let (s, notes) = revalidate(&spec);
    json!({"spec": s, "notes": notes})
}

#[tauri::command]
pub fn start_generation(state: State<AppState>, app: AppHandle, spec: AppSpec, prompt: String, project_id: Option<String>, build_type: String) -> AppResult<String> {
    let (spec, _) = revalidate(&spec);
    Ok(spawn_job(&state, &app, move |eng| async move { eng.generate(spec, &prompt, project_id, true, &build_type).await }))
}

#[tauri::command]
pub fn cancel_job(state: State<AppState>, job: String) -> bool {
    if let Some(c) = state.jobs.lock().unwrap().get(&job) { c.store(true, Ordering::Relaxed); true } else { false }
}

// ------------------------------------------------------------------ projects

#[tauri::command]
pub fn list_projects(state: State<AppState>) -> AppResult<Vec<crate::db::ProjectRow>> { state.db.projects() }

#[tauri::command]
pub fn get_project(state: State<AppState>, id: String) -> AppResult<Value> {
    let row = state.db.project(&id)?.ok_or_else(|| AppError::msg("Unknown project"))?;
    let dir = PathBuf::from(&row.path);
    let spec = load_spec(&dir).ok();
    Ok(json!({"project": row, "spec": spec, "exists": dir.is_dir(), "signing": signing::public(&id), "builds": state.db.builds(Some(&id), 20)?}))
}

#[tauri::command]
pub fn delete_project(state: State<AppState>, id: String, delete_files: bool) -> AppResult<()> {
    let row = state.db.project(&id)?.ok_or_else(|| AppError::msg("Unknown project"))?;
    if delete_files {
        let dir = check_path(&state.settings(), &row.path)?;
        let projects = state.settings().projects_dir.canonicalize()?;
        if dir == projects || !dir.starts_with(&projects) { return Err(AppError::Security("Refusing to delete this folder.".into())); }
        std::fs::remove_dir_all(dir)?;
    }
    state.db.delete_project(&id)
}

#[derive(Serialize)]
pub struct FileEntry { pub path: String, pub dir: bool, pub size: u64 }

#[tauri::command]
pub fn project_files(state: State<AppState>, id: String) -> AppResult<Vec<FileEntry>> {
    let dir = project_dir(&state, &id)?;
    let mut out = vec![];
    for e in walkdir::WalkDir::new(&dir).sort_by_file_name().into_iter().filter_entry(|e| {
        let n = e.file_name().to_string_lossy();
        !(n == "build" || n == ".gradle" || n == ".git" || n == ".idea" || n == "logs")
    }).filter_map(|e| e.ok()) {
        let rel = e.path().strip_prefix(&dir).unwrap().to_string_lossy().to_string();
        if rel.is_empty() { continue; }
        out.push(FileEntry { path: rel, dir: e.file_type().is_dir(), size: e.metadata().map(|m| m.len()).unwrap_or(0) });
    }
    Ok(out)
}

#[tauri::command]
pub fn read_project_file(state: State<AppState>, id: String, path: String) -> AppResult<String> {
    let dir = project_dir(&state, &id)?;
    let p = inside(&dir, &path)?;
    let meta = std::fs::metadata(&p)?;
    if meta.len() > 2_000_000 { return Err(AppError::msg("File too large to open in the editor")); }
    let bytes = std::fs::read(&p)?;
    String::from_utf8(bytes).map_err(|_| AppError::msg("Binary file"))
}

#[tauri::command]
pub fn write_project_file(state: State<AppState>, id: String, path: String, content: String) -> AppResult<()> {
    let dir = project_dir(&state, &id)?;
    if !allowed_project_file(&path) { return Err(AppError::Security(format!("This file type cannot be edited here: {path}"))); }
    let p = inside(&dir, &path)?;
    safe_write(&p, content.as_bytes())
}

#[tauri::command]
pub fn start_build(state: State<AppState>, app: AppHandle, id: String, build_type: String) -> AppResult<String> {
    let dir = project_dir(&state, &id)?;
    let bt = if ["debug", "release", "bundle"].contains(&build_type.as_str()) { build_type } else { "debug".into() };
    Ok(spawn_job(&state, &app, move |eng| async move {
        let spec = load_spec(&dir)?;
        // keep the wrapper and local.properties current (SDK folder may have changed)
        safe_write(&dir.join("local.properties"), format!("sdk.dir={}\n", eng.settings.sdk_dir.display()).as_bytes())?;
        scaffold::copy_wrapper(&dir, &crate::paths::wrapper_template_dir())?;
        let _ = history::commit(&dir, &eng.settings, "Manual changes before build").await;
        eng.build_and_deliver(&id, &dir, &spec, &bt, true, HashMap::new(), vec![], vec![]).await
    }))
}

#[tauri::command]
pub fn start_modify(state: State<AppState>, app: AppHandle, id: String, request: String, build: bool) -> AppResult<String> {
    let dir = project_dir(&state, &id)?;
    Ok(spawn_job(&state, &app, move |eng| async move {
        let r = eng.modify(&id, &request).await?;
        let mut out = json!({"edit": r});
        if build && !r.changed_files.is_empty() {
            let spec = load_spec(&dir)?;
            let report = eng.build_and_deliver(&id, &dir, &spec, "debug", true, r.fallbacks.clone(), r.screens.clone(), r.notes.clone()).await?;
            out["build"] = serde_json::to_value(report)?;
        }
        Ok(out)
    }))
}

#[tauri::command]
pub async fn project_history(state: State<'_, AppState>, id: String) -> AppResult<Vec<history::Version>> {
    let dir = project_dir(&state, &id)?;
    history::log(&dir, &state.settings()).await
}

#[tauri::command]
pub async fn history_diff(state: State<'_, AppState>, id: String, version: String) -> AppResult<String> {
    let dir = project_dir(&state, &id)?;
    history::diff(&dir, &state.settings(), &version).await
}

#[tauri::command]
pub async fn history_restore(state: State<'_, AppState>, id: String, version: String) -> AppResult<Option<String>> {
    let dir = project_dir(&state, &id)?;
    history::restore(&dir, &state.settings(), &version).await
}

#[tauri::command]
pub fn list_builds(state: State<AppState>, project_id: Option<String>) -> AppResult<Vec<crate::db::BuildRow>> {
    state.db.builds(project_id.as_deref(), 200)
}

// ------------------------------------------------------------------ templates

#[tauri::command]
pub fn list_templates() -> Vec<templates::TemplateInfo> { templates::list() }

#[tauri::command]
pub fn template_spec(id: String, name: String, package: String) -> AppResult<AppSpec> {
    templates::spec(&id, &name, &package).ok_or_else(|| AppError::msg("Unknown template"))
}

/// A template's built-in security/privacy configuration (so the studio can pre-load it).
#[tauri::command]
pub fn template_tech(id: String) -> Option<crate::android::techconfig::TechConfig> { templates::template_tech(&id) }

#[tauri::command]
pub fn create_from_template(state: State<AppState>, app: AppHandle, id: String, name: String, package: String, tech: Option<crate::android::techconfig::TechConfig>) -> AppResult<String> {
    if let Some(t) = &tech {
        let issues = crate::android::techconfig::check(t, 0, crate::android::versions::TARGET_SDK);
        if crate::android::techconfig::has_errors(&issues) {
            return Err(AppError::msg(issues.iter().filter(|i| i.level == "error").map(|i| i.message.clone()).collect::<Vec<_>>().join(" ")));
        }
    }
    let tech = tech.or_else(|| templates::template_tech(&id));
    let spec = templates::spec_with(&id, &name, &package, tech).ok_or_else(|| AppError::msg("Unknown template"))?;
    let prompt = format!("Template: {}", spec.name);
    Ok(spawn_job(&state, &app, move |eng| async move { eng.generate(spec, &prompt, None, false, "debug").await }))
}

// ------------------------------------------------------------------ visual designer

#[tauri::command]
pub fn designer_components() -> Vec<&'static str> { designer::COMPONENTS.to_vec() }

#[tauri::command]
pub fn designer_get(state: State<AppState>, id: String, screen: String) -> AppResult<Value> {
    let dir = project_dir(&state, &id)?;
    let spec = load_spec(&dir)?;
    let sc = spec.screen(&screen).ok_or_else(|| AppError::msg("Unknown screen"))?;
    let file = dir.join(format!(".las/designs/{}.json", sc.id));
    let tree: designer::DesignNode = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_else(|| designer::default_tree(sc));
    Ok(json!({"tree": tree, "spec": spec, "has_design": file.is_file()}))
}

#[tauri::command]
pub async fn designer_apply(state: State<'_, AppState>, id: String, screen: String, tree: designer::DesignNode) -> AppResult<Value> {
    let dir = project_dir(&state, &id)?;
    let mut spec = load_spec(&dir)?;
    let idx = spec.screens.iter().position(|s| s.id == screen).ok_or_else(|| AppError::msg("Unknown screen"))?;
    spec.screens[idx].kind = "designed".into();
    let sc = spec.screens[idx].clone();
    let code = designer::to_compose(&spec, &sc, &tree);
    let check = crate::android::kotlin_check::check_screen(&spec, &sc, &code);
    if !check.problems.is_empty() { return Err(AppError::msg(check.problems.join(" "))); }
    safe_write(&dir.join(format!(".las/designs/{}.json", sc.id)), serde_json::to_string_pretty(&tree)?.as_bytes())?;
    safe_write(&inside(&dir, &scaffold::screen_file(&spec, &sc.id))?, check.code.as_bytes())?;
    safe_write(&dir.join(".las/spec.json"), serde_json::to_string_pretty(&spec)?.as_bytes())?;
    let commit = history::commit(&dir, &state.settings(), &format!("Visual editor: {}", sc.title)).await.unwrap_or(None);
    Ok(json!({"code": check.code, "commit": commit}))
}

#[tauri::command]
pub fn designer_preview(state: State<AppState>, id: String, screen: String, tree: designer::DesignNode) -> AppResult<String> {
    let dir = project_dir(&state, &id)?;
    let spec = load_spec(&dir)?;
    let sc = spec.screen(&screen).ok_or_else(|| AppError::msg("Unknown screen"))?;
    Ok(designer::to_compose(&spec, sc, &tree))
}

// ------------------------------------------------------------------ devices

#[tauri::command]
pub async fn list_devices(state: State<'_, AppState>) -> AppResult<Vec<device::Device>> { device::devices(&state.settings()).await }

#[tauri::command]
pub async fn install_apk(state: State<'_, AppState>, serial: String, path: String) -> AppResult<String> {
    let s = state.settings();
    let p = check_path(&s, &path)?;
    device::install(&s, &serial, &p).await
}

#[tauri::command]
pub async fn launch_test(state: State<'_, AppState>, serial: String, path: String, package: String) -> AppResult<device::LaunchTest> {
    let s = state.settings();
    let p = check_path(&s, &path)?;
    device::launch_test(&s, &serial, &p, &package).await
}

#[tauri::command]
pub async fn list_avds(state: State<'_, AppState>) -> AppResult<Vec<String>> { device::avds(&state.settings()).await }

#[tauri::command]
pub fn start_emulator(state: State<AppState>, avd: String) -> AppResult<()> { device::start_emulator(&state.settings(), &avd) }

/// Start the installed app on a device, take a screenshot of the real running app and return it as a data URL.
/// The picture is also kept in the project (.las/screenshots/).
#[tauri::command]
pub async fn device_screenshot(state: State<'_, AppState>, id: String, serial: String, launch: bool) -> AppResult<Value> {
    use base64::Engine as _;
    let s = state.settings();
    let row = state.db.project(&id)?.ok_or_else(|| AppError::msg("Unknown project"))?;
    if launch {
        device::launch(&s, &serial, &row.package).await?;
        tokio::time::sleep(std::time::Duration::from_secs(4)).await;
    }
    let dest = PathBuf::from(&row.path).join(".las/screenshots").join(format!("{}.png", chrono::Local::now().format("%Y%m%d-%H%M%S")));
    device::screenshot(&s, &serial, &dest).await?;
    let bytes = std::fs::read(&dest)?;
    Ok(json!({"path": dest, "data_url": format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))}))
}

// ------------------------------------------------------------------ signing

#[tauri::command]
pub fn signing_get(id: String) -> signing::SigningPublic { signing::public(&id) }

#[tauri::command]
pub async fn signing_create(state: State<'_, AppState>, id: String, name: String, organization: String, password: String) -> AppResult<signing::SigningPublic> {
    signing::create(&id, &state.settings(), &name, &organization, &password).await
}

#[tauri::command]
pub fn signing_save(id: String, config: signing::SigningConfig) -> AppResult<signing::SigningPublic> {
    signing::save(&id, &config)?;
    Ok(signing::public(&id))
}

#[tauri::command]
pub fn signing_remove(id: String) -> AppResult<()> { signing::remove(&id) }

// ------------------------------------------------------------------ files

/// "Download APK": copy a delivered file to a place the user picked in the save dialog.
#[tauri::command]
pub fn export_file(state: State<AppState>, src: String, dst: String) -> AppResult<String> {
    let s = state.settings();
    let src = check_path(&s, &src)?;
    let ext = src.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    if !["apk", "aab", "zip", "json", "log"].contains(&ext.as_str()) { return Err(AppError::Security("Only build outputs can be exported.".into())); }
    let dst = PathBuf::from(dst);
    if dst.is_dir() { return Err(AppError::msg("Choose a file name, not a folder.")); }
    std::fs::copy(&src, &dst)?;
    Ok(dst.to_string_lossy().to_string())
}

#[tauri::command]
pub fn read_text(state: State<AppState>, path: String) -> AppResult<String> {
    let p = check_path(&state.settings(), &path)?;
    let t = std::fs::read(&p)?;
    let s = String::from_utf8_lossy(&t);
    let max = 3_000_000;
    Ok(if s.len() > max { format!("[…first {} KB left out…]\n{}", (s.len() - max) / 1024, &s[s.len() - max..]) } else { s.to_string() })
}

#[tauri::command]
pub fn reveal(state: State<AppState>, app: AppHandle, path: String) -> AppResult<()> {
    use tauri_plugin_opener::OpenerExt;
    let p = check_path(&state.settings(), &path)?;
    if p.is_dir() {
        app.opener().open_path(p.to_string_lossy(), None::<&str>).map_err(|e| AppError::msg(e.to_string()))
    } else {
        app.opener().reveal_item_in_dir(&p).map_err(|e| AppError::msg(e.to_string()))
    }
}
