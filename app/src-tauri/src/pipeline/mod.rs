//! The autonomous generation engine.
//!
//!   prompt ─► analysis (AI) ─► specification (AI + normalize) ─► [user review]
//!          ─► project scaffold (deterministic) ─► screens (AI, from baselines) ─► static checks/fixes
//!          ─► Gradle build ─► error analysis ─► targeted AI fixes ─► rebuild (limited, no repeated fixes)
//!          ─► APK validation (zip, aapt2, apksigner) ─► delivery to ~/AndroidProjects/Builds
//!
//! The final state is SUCCESS only when a valid, verified APK exists. Every fallback is reported.
pub mod apk;
pub mod benchmark;
pub mod deliver;
pub mod device;
pub mod edit;
pub mod gradle;
pub mod history;
pub mod project_check;
pub mod prompts;
pub mod repair;
pub mod security_score;
pub mod signing;

use crate::ai::{extract_code, extract_json, Ai, Message};
use crate::android::generic::{baseline_is_complete, baseline_screen};
use crate::android::kotlin_check::check_screen;
use crate::android::scaffold::{contract, screen_file, write_project};
use crate::android::spec::{normalize, AppSpec, UserConfig};
use crate::config::Settings;
use crate::db::{BuildRow, Db, ProjectRow};
use crate::error::{AppError, AppResult};
use crate::paths;
use crate::security::{inside, safe_name, safe_write};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

#[derive(Debug, Clone, Serialize)]
pub struct Event {
    pub job: String,
    /// stage | log | token | notice | done | error
    pub kind: String,
    pub stage: String,
    /// running | ok | failed | skipped | warning
    pub status: String,
    pub message: String,
    pub data: Value,
}

pub type Emit = Arc<dyn Fn(Event) + Send + Sync>;

pub const STAGES: &[(&str, &str)] = &[
    ("analysis", "Prompt analysis"),
    ("specification", "Application specification"),
    ("design", "Application design"),
    ("project", "Project generation"),
    ("implementation", "Implementation"),
    ("validation", "Code validation"),
    ("build", "Android compilation"),
    ("fix", "Automatic error correction"),
    ("apk", "APK validation"),
    ("delivery", "Delivery"),
];

#[derive(Clone)]
pub struct Engine {
    pub settings: Settings,
    pub db: Arc<Db>,
    pub emit: Emit,
    pub job: String,
    pub cancel: Arc<AtomicBool>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SpecProposal {
    pub spec: AppSpec,
    pub notes: Vec<String>,
    pub questions: Vec<String>,
    pub analysis: Value,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScreenReport {
    pub id: String,
    pub title: String,
    /// ai | baseline | baseline-fallback | designed | unchanged
    pub source: String,
    pub complete: bool,
    pub notes: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct BuildReport {
    /// SUCCESS | FAILED | CANCELLED
    pub status: String,
    pub project_id: String,
    pub project_dir: String,
    pub build_id: String,
    pub message: String,
    pub attempts: u32,
    pub delivery: Option<deliver::Delivery>,
    pub validation: Option<apk::Validation>,
    pub screens: Vec<ScreenReport>,
    pub features: Vec<Value>,
    pub tests: Vec<apk::Check>,
    pub errors: Vec<gradle::BuildError>,
    pub log_path: Option<String>,
    pub notes: Vec<String>,
    /// Plain-language explanation when no APK was produced.
    pub plain: Option<crate::explain::Plain>,
    /// What was repaired automatically, in plain words.
    pub repairs: Vec<String>,
    pub repair_log: Vec<repair::RepairEntry>,
    /// Project checks (navigation, resources, manifest, crash patterns) and APK-vs-spec checks.
    pub project_checks: Vec<apk::Check>,
    pub risks: Vec<project_check::Risk>,
    pub quality: project_check::QualityLevel,
    /// Model(s) that wrote and repaired the code.
    pub model: String,
    /// Privacy & security score, from the configuration and the APK checks.
    pub security: security_score::SecurityScore,
}

pub fn hash(s: &str) -> String {
    hex::encode(Sha256::digest(s.as_bytes()))
}

impl Engine {
    pub fn ev(&self, kind: &str, stage: &str, status: &str, message: impl Into<String>, data: Value) {
        (self.emit)(Event { job: self.job.clone(), kind: kind.into(), stage: stage.into(), status: status.into(), message: message.into(), data });
    }
    pub fn stage(&self, stage: &str, status: &str, message: impl Into<String>) {
        self.ev("stage", stage, status, message, Value::Null);
        if let Some(p) = crate::explain::plain_stage(stage, status) {
            self.explain(stage, status, p);
        }
    }
    /// A message for the user in plain language (shown in the activity feed).
    pub fn explain(&self, stage: &str, status: &str, message: impl Into<String>) {
        self.ev("explain", stage, status, message, Value::Null);
    }
    pub fn log(&self, stage: &str, message: impl Into<String>) {
        self.ev("log", stage, "running", message, Value::Null);
    }
    pub fn notice(&self, stage: &str, message: impl Into<String>) {
        self.ev("notice", stage, "warning", message, Value::Null);
    }
    pub fn cancelled(&self) -> bool { self.cancel.load(Ordering::Relaxed) }
    pub(crate) fn check_cancel(&self) -> AppResult<()> {
        if self.cancelled() { Err(AppError::msg("Cancelled")) } else { Ok(()) }
    }

    pub fn ai(&self) -> AppResult<Ai> { Ai::from_settings(&self.settings, self.cancel.clone()) }
    /// The model for a stage: "analysis", "code" or "fix" (Settings › AI › models per stage).
    pub fn ai_for(&self, role: &str) -> AppResult<Ai> { Ai::for_role(&self.settings, role, self.cancel.clone()) }

    pub(crate) async fn ask(&self, ai: &Ai, stage: &str, msgs: Vec<Message>, json: bool) -> AppResult<String> {
        let me = self.clone();
        let st = stage.to_string();
        let cb = move |t: &str| me.ev("token", &st, "running", t, Value::Null);
        ai.chat(&msgs, json, Some(&cb)).await
    }

    /// JSON stage with one repair round when the model's answer is not valid JSON.
    async fn ask_json(&self, ai: &Ai, stage: &str, msgs: Vec<Message>) -> AppResult<Value> {
        let answer = self.ask(ai, stage, msgs.clone(), true).await?;
        if let Some(v) = extract_json(&answer) { return Ok(v); }
        self.log(stage, "The answer was not valid JSON; asking the model to repair it.");
        let mut m = msgs;
        m.push(Message::assistant(answer));
        m.push(Message::user("That was not a single valid JSON object. Reply again with only the JSON object, no other text."));
        let answer = self.ask(ai, stage, m, true).await?;
        extract_json(&answer).ok_or_else(|| AppError::msg("The AI model did not produce valid JSON twice. Try again, or choose a larger model."))
    }

    // ------------------------------------------------------------------ stage 1 + 2

    pub async fn propose_spec(&self, prompt: &str, cfg: &UserConfig) -> AppResult<SpecProposal> {
        let ai = self.ai_for("analysis")?;
        self.stage("analysis", "running", "Understanding the request");
        if looks_like_game(prompt) {
            self.explain("analysis", "warning", "Games with moving graphics, physics or levels can't be made yet. I can build simple games (tic-tac-toe, guess-the-number, rock-paper-scissors) and apps made of lists, forms, overviews and statistics — so you'll get the closest fit to your description.");
        }
        let analysis = self.ask_json(&ai, "analysis", vec![Message::system(prompts::ANALYSIS_SYSTEM), Message::user(prompt)]).await?;
        let questions: Vec<String> = analysis["questions"].as_array().map(|a| a.iter().filter_map(|q| q.as_str().map(String::from)).filter(|q| !q.trim().is_empty()).take(2).collect()).unwrap_or_default();
        self.stage("analysis", "ok", format!("{} features, {} screens identified", analysis["features"].as_array().map(|a| a.len()).unwrap_or(0), analysis["screens"].as_array().map(|a| a.len()).unwrap_or(0)));
        self.check_cancel()?;

        self.stage("specification", "running", "Writing the application specification");
        let choices = serde_json::to_string_pretty(&json!({
            "name": cfg.name, "package": cfg.package, "description": cfg.description, "theme_mode": cfg.theme_mode,
            "primary_color": cfg.primary_color, "secondary_color": cfg.secondary_color, "design_style": cfg.design_style,
            "orientation": cfg.orientation, "min_sdk": cfg.tech.as_ref().map(|t| t.min_sdk).unwrap_or(cfg.min_sdk),
            "technical_configuration": cfg.tech.as_ref().map(|t| format!("{} — the app can only use what this configuration offers{}",
                crate::android::techconfig::describe(t),
                if t.storage == "none" { "; nothing is saved when the app closes" } else { "" })),
            "main_screens_navigation": cfg.tech.as_ref().map(|t| t.navigation.clone()),
        }))?;
        let raw = self.ask_json(&ai, "specification", vec![
            Message::system(prompts::spec_system()),
            Message::user(prompts::spec_user(prompt, &analysis.to_string(), &choices)),
        ]).await?;
        let mut raw = raw;
        if raw.get("name").and_then(|x| x.as_str()).unwrap_or("").is_empty() {
            raw["name"] = analysis["app_name"].clone();
        }
        let (spec, notes) = normalize(&raw, cfg, prompt);
        for n in &notes { self.notice("specification", n.clone()); }
        self.stage("specification", "ok", format!("{}: {} screens, {} data entities", spec.name, spec.screens.len(), spec.entities.len()));
        Ok(SpecProposal { spec, notes, questions, analysis })
    }

    // ------------------------------------------------------------------ project

    /// Pick (or reuse) the folder of a project.
    pub fn project_dir_for(&self, spec: &AppSpec, project_id: Option<&str>) -> AppResult<PathBuf> {
        if let Some(id) = project_id {
            if let Some(p) = self.db.project(id)? { return Ok(PathBuf::from(p.path)); }
        }
        std::fs::create_dir_all(&self.settings.projects_dir)?;
        let base = safe_name(&spec.name);
        for i in 0..1000 {
            let name = if i == 0 { base.clone() } else { format!("{base}{}", i + 1) };
            if name == "Builds" { continue; }
            let d = self.settings.projects_dir.join(&name);
            if !d.exists() { return Ok(d); }
        }
        Err(AppError::msg("Could not find a free project folder name"))
    }

    pub fn save_project_row(&self, id: &str, dir: &Path, spec: &AppSpec, prompt: &str, status: &str) -> AppResult<()> {
        let now = chrono::Local::now().to_rfc3339();
        let existing = self.db.project(id)?;
        self.db.upsert_project(&ProjectRow {
            id: id.into(), name: spec.name.clone(), package: spec.package.clone(), path: dir.to_string_lossy().into(),
            description: spec.description.clone(),
            prompt: existing.as_ref().map(|p| p.prompt.clone()).filter(|p| !p.is_empty()).unwrap_or_else(|| prompt.into()),
            created: existing.as_ref().map(|p| p.created.clone()).unwrap_or_else(|| now.clone()), updated: now, status: status.into(),
            last_apk: existing.and_then(|p| p.last_apk), icon_color: spec.primary_color.clone(),
        })
    }

    /// Stages 3–10 for a reviewed spec. `use_ai = false` builds the deterministic app only (templates).
    pub async fn generate(&self, spec: AppSpec, prompt: &str, project_id: Option<String>, use_ai: bool, build_type: &str) -> AppResult<BuildReport> {
        let id = project_id.clone().unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
        let dir = self.project_dir_for(&spec, project_id.as_deref())?;
        self.stage("design", "running", "Design system and UI architecture");
        self.log("design", format!("Style: {} · radius {}dp · spacing {}dp · cards {} · buttons {} · navigation {}",
            spec.design.style, spec.design.corner_radius, spec.design.spacing, spec.design.card_style, spec.design.button_style, spec.design.navigation));
        self.log("design", format!("Colors: primary {} secondary {} · theme {} · launcher glyph '{}'", spec.primary_color, spec.secondary_color, spec.theme_mode, spec.icon_glyph));
        self.stage("design", "ok", format!("{} screens, {} in navigation", spec.screens.len(), spec.bottom_nav().len()));

        self.stage("project", "running", format!("Creating the Android project in {}", dir.display()));
        let written = write_project(&dir, &spec, &self.settings.sdk_dir, &paths::wrapper_template_dir(), true)?;
        self.save_project_row(&id, &dir, &spec, prompt, "generating")?;
        if let Err(e) = history::commit(&dir, &self.settings, "Project generated from specification").await {
            self.notice("project", format!("Version history unavailable: {e}"));
        }
        self.stage("project", "ok", format!("{} files written (Gradle {}, AGP {}, Kotlin {}, compileSdk {})", written.len(),
            crate::android::versions::GRADLE, crate::android::versions::AGP, crate::android::versions::KOTLIN, crate::android::versions::COMPILE_SDK));
        self.check_cancel()?;

        let mut reports: Vec<ScreenReport> = vec![];
        let mut fallbacks: HashMap<String, String> = HashMap::new();
        if use_ai {
            let ai = self.ai_for("code")?;
            self.stage("implementation", "running", format!("Writing {} screens with {}", spec.screens.len(), ai.model));
            // A model that keeps answering with reasoning only would cost minutes per screen for nothing.
            let mut empty_answers = 0usize;
            for (i, s) in spec.screens.iter().enumerate() {
                self.check_cancel()?;
                let rel = screen_file(&spec, &s.id);
                let baseline = baseline_screen(&spec, s);
                fallbacks.insert(rel.clone(), baseline.clone());
                if s.kind == "designed" {
                    reports.push(ScreenReport { id: s.id.clone(), title: s.title.clone(), source: "designed".into(), complete: true, notes: vec![] });
                    continue;
                }
                // Calculators, counters and timers are generated deterministically and correctly; the AI never
                // touches them, so these app types always work regardless of the model.
                if crate::android::generic::is_tool_kind(&s.kind) {
                    safe_write(&inside(&dir, &rel)?, baseline.as_bytes())?;
                    self.log("implementation", format!("[{}/{}] {}Screen ({}) — built directly", i + 1, spec.screens.len(), s.id, s.kind));
                    reports.push(ScreenReport { id: s.id.clone(), title: s.title.clone(), source: "builtin".into(), complete: true, notes: vec![] });
                    continue;
                }
                self.log("implementation", format!("[{}/{}] {}Screen ({})", i + 1, spec.screens.len(), s.id, s.kind));
                if empty_answers >= 2 {
                    reports.push(ScreenReport { id: s.id.clone(), title: s.title.clone(), source: "baseline-fallback".into(),
                        complete: baseline_is_complete(&s.kind), notes: vec!["skipped: the model gave no usable answers for the previous screens".into()] });
                    continue;
                }
                let r = self.implement_screen(&ai, &spec, &s.id, &baseline).await;
                match r {
                    Ok((code, notes, incomplete)) => {
                        empty_answers = 0;
                        safe_write(&inside(&dir, &rel)?, code.as_bytes())?;
                        reports.push(ScreenReport { id: s.id.clone(), title: s.title.clone(), source: "ai".into(), complete: incomplete.is_empty(), notes: [notes, incomplete].concat() });
                    }
                    Err(e) => {
                        if self.cancelled() { return Err(e); }
                        let msg = e.to_string();
                        if msg.contains("only produced its reasoning") || msg.contains("(almost) empty") { empty_answers += 1; } else { empty_answers = 0; }
                        if empty_answers == 2 {
                            self.explain("implementation", "warning", format!("The model {} keeps answering without code. I'm using the ready-made screens for the rest of the app so you still get a working app. A coding model such as qwen2.5-coder works much better for this.", ai.model));
                        }
                        self.notice("implementation", format!("{}Screen: {e}. Using the standard implementation.", s.id));
                        self.explain("implementation", "warning", format!("The AI couldn't write the “{}” screen well enough, so I'm using a ready-made version of it.", s.title));
                        reports.push(ScreenReport { id: s.id.clone(), title: s.title.clone(), source: "baseline-fallback".into(),
                            complete: baseline_is_complete(&s.kind), notes: vec![format!("AI implementation failed: {e}")] });
                    }
                }
            }
            self.stage("implementation", "ok", format!("{} of {} screens written by the AI", reports.iter().filter(|r| r.source == "ai").count(), spec.screens.len()));
            let _ = history::commit(&dir, &self.settings, "AI implementation of the screens").await;
        } else {
            self.stage("implementation", "skipped", "Template: standard screens, no AI needed");
            for s in &spec.screens {
                reports.push(ScreenReport { id: s.id.clone(), title: s.title.clone(), source: "baseline".into(), complete: baseline_is_complete(&s.kind), notes: vec![] });
            }
        }
        self.build_and_deliver(&id, &dir, &spec, build_type, use_ai, fallbacks, reports, vec![]).await
    }

    /// Ask the AI for one screen; static check; one AI repair round for static problems.
    pub async fn implement_screen(&self, ai: &Ai, spec: &AppSpec, screen_id: &str, baseline: &str) -> AppResult<(String, Vec<String>, Vec<String>)> {
        let screen = spec.screen(screen_id).unwrap();
        let c = contract(spec);
        let msgs = vec![Message::system(prompts::SCREEN_SYSTEM), Message::user(prompts::screen_user(spec, screen_id, &c, baseline))];
        let answer = self.ask(ai, "implementation", msgs.clone(), false).await?;
        let mut r = check_screen(spec, screen, &extract_code(&answer, "kotlin"));
        for f in &r.fixes { self.log("validation", format!("{screen_id}Screen: {f}")); }
        if !r.problems.is_empty() {
            self.log("validation", format!("{screen_id}Screen: {}", r.problems.join(" ")));
            let mut m = msgs;
            m.push(Message::assistant(answer));
            m.push(Message::user(format!("The file has these problems:\n- {}\nReturn the complete corrected file body (no package, no imports).", r.problems.join("\n- "))));
            let answer = self.ask(ai, "validation", m, false).await?;
            r = check_screen(spec, screen, &extract_code(&answer, "kotlin"));
            if !r.problems.is_empty() {
                return Err(AppError::msg(format!("static problems remain ({})", r.problems.join(" "))));
            }
        }
        Ok((r.code, r.fixes, r.incomplete))
    }

    // ------------------------------------------------------------------ build loop

    #[allow(clippy::too_many_arguments)]
    pub async fn build_and_deliver(&self, project_id: &str, dir: &Path, spec: &AppSpec, build_type: &str, use_ai: bool,
                                   mut fallbacks: HashMap<String, String>, mut reports: Vec<ScreenReport>, mut notes: Vec<String>) -> AppResult<BuildReport> {
        let s = &self.settings;
        let build_id = uuid::Uuid::new_v4().to_string();
        let started = chrono::Local::now();
        let t0 = std::time::Instant::now();
        let mut full_log = String::new();
        let mut attempts = 0u32;
        let mut seen: HashSet<String> = HashSet::new();
        let mut per_file_attempts: HashMap<String, u32> = HashMap::new();
        let (env, secrets) = signing::env_for(project_id, build_type)?;
        if build_type != "debug" && env.is_empty() {
            let n = "No release keystore is configured for this project: the release output will be unsigned and cannot be installed. Configure signing in the project's Build settings.".to_string();
            self.notice("build", n.clone());
            notes.push(n);
        }
        let logs_dir = dir.join(".las/logs");
        std::fs::create_dir_all(&logs_dir)?;
        let log_path = logs_dir.join(format!("build-{}.log", started.format("%Y%m%d-%H%M%S")));

        let ai = if use_ai && s.auto_fix { self.ai_for("fix").ok() } else { None };
        let model_used = if use_ai {
            let mut m: Vec<String> = vec![self.settings.model.clone()];
            for x in [&self.settings.model_code, &self.settings.model_fix] { if !x.is_empty() && !m.contains(x) { m.push(x.clone()); } }
            m.join(" + ")
        } else { String::new() };
        let limit = s.retry_limit.clamp(0, 10);
        let mut rlog = repair::RepairLog::default();
        let generated: HashMap<String, String> = crate::android::scaffold::generate(spec).files.into_iter().collect();

        // ---- project checks before building (+ one repair round for likely crash patterns)
        self.stage("validation", "running", "Checking navigation, resources, manifest and common crash patterns");
        // The chosen configuration is a rule, not a hint: screens that ignore it are repaired (one AI attempt)
        // or replaced by the baseline screen, which always follows the configuration.
        let mut by_file: std::collections::BTreeMap<String, Vec<String>> = Default::default();
        for (file, reason) in project_check::config_violations(dir, spec) { by_file.entry(file).or_default().push(reason); }
        for (file, reasons) in by_file {
            self.check_cancel()?;
            let id = file.rsplit('/').next().unwrap_or("").trim_end_matches("Screen.kt").to_string();
            let Some(screen) = spec.screen(&id) else { continue };
            let Ok(path) = inside(dir, &file) else { continue };
            let current = std::fs::read_to_string(&path).unwrap_or_default();
            self.explain("validation", "running", format!("{} doesn't follow your configuration yet ({}). I'm correcting it.", crate::explain::area(&file, Some(spec)), reasons.join("; ")));
            let mut fixed = false;
            if let Some(ai) = ai.as_ref() {
                let msgs = vec![Message::system(prompts::FIX_SYSTEM), Message::user(prompts::fix_user(&file,
                    &format!("The code compiles but breaks the app's CONFIGURATION rules (see the contract):\n- {}\nRewrite the screen so it follows the configuration. Keep every feature.", reasons.join("\n- ")),
                    &current, &contract(spec)))];
                if let Ok(answer) = self.ask(ai, "validation", msgs, false).await {
                    let r = check_screen(spec, screen, &extract_code(&answer, "kotlin"));
                    if r.problems.is_empty() && repair::guard(&current, &r.code).is_ok() {
                        safe_write(&path, r.code.as_bytes())?;
                        fixed = !project_check::config_violations(dir, spec).iter().any(|(f, _)| f == &file);
                        if !fixed { safe_write(&path, current.as_bytes())?; }
                    }
                }
            }
            if !fixed {
                safe_write(&path, crate::android::generic::baseline_screen(spec, screen).as_bytes())?;
            }
            rlog.add(repair::RepairEntry { attempt: 0, file: file.clone(), area: crate::explain::area(&file, Some(spec)), errors: reasons.len(),
                causes: vec!["configuration".into()], action: if fixed { "fixed".into() } else { "fallback".into() },
                detail: format!("configuration enforced: {}", reasons.join("; ")),
                plain: if fixed { format!("Made {} follow your configuration.", crate::explain::area(&file, Some(spec))) }
                       else { format!("Replaced {} with the standard version that follows your configuration.", crate::explain::area(&file, Some(spec))) } });
        }
        let mut pre = project_check::check_project(dir, spec);
        if let Some(ai) = ai.as_ref() {
            let mut risky: std::collections::BTreeMap<String, Vec<project_check::Risk>> = Default::default();
            for r in &pre.risks { risky.entry(r.file.clone()).or_default().push(r.clone()); }
            for (file, risks) in risky {
                self.check_cancel()?;
                let id = file.rsplit('/').next().unwrap_or("").trim_end_matches("Screen.kt").to_string();
                let Some(screen) = spec.screen(&id) else { continue };
                let Ok(path) = inside(dir, &file) else { continue };
                let current = std::fs::read_to_string(&path).unwrap_or_default();
                let issues: String = risks.iter().map(|r| format!("line {}: {}\n", r.line, r.detail)).collect();
                self.explain("validation", "running", format!("{} I'm making it safer.", risks[0].plain));
                let msgs = vec![Message::system(prompts::FIX_SYSTEM), Message::user(prompts::fix_user(&file,
                    &format!("These are not compiler errors but patterns that crash at runtime. Make them safe (use firstOrNull/toIntOrNull/?.let, check isEmpty() before dividing by size, no !!):\n{issues}"),
                    &current, &contract(spec)))];
                if let Ok(answer) = self.ask(ai, "validation", msgs, false).await {
                    let r = check_screen(spec, screen, &extract_code(&answer, "kotlin"));
                    let new_risks = project_check::runtime_risks(&file, &screen.title, &crate::android::kotlin_check::strip_strings_and_comments(&r.code), spec.permissions.iter().any(|p| p.ends_with("INTERNET")));
                    let ok = r.problems.is_empty() && repair::guard(&current, &r.code).is_ok() && new_risks.len() < risks.len();
                    rlog.add(repair::RepairEntry { attempt: 0, file: file.clone(), area: crate::explain::area(&file, Some(spec)), errors: risks.len(),
                        causes: risks.iter().map(|r| r.kind.clone()).collect(), action: if ok { "fixed".into() } else { "rejected".into() },
                        detail: if ok { "runtime-risk patterns made safe".into() } else { "proposed change was not safer or removed features".into() },
                        plain: if ok { format!("Made {} safer.", crate::explain::area(&file, Some(spec))) } else { String::new() } });
                    if ok { safe_write(&path, r.code.as_bytes())?; }
                }
            }
            pre = project_check::check_project(dir, spec);
        }
        for c in &pre.checks { self.log("validation", format!("[{}] {} {}", c.status, c.name, c.detail)); }
        for r in &pre.risks { self.log("validation", format!("[risk] {}:{} {}", r.file, r.line, r.detail)); }
        if !pre.unreachable.is_empty() {
            self.explain("validation", "warning", format!("Some screens can't be reached from the start screen yet: {}.", pre.unreachable.join(", ")));
        }
        self.stage("validation", if pre.has_failures() || !pre.risks.is_empty() { "warning" } else { "ok" },
            format!("{} checks, {} possible crash pattern(s)", pre.checks.len(), pre.risks.len()));

        let outcome = loop {
            self.check_cancel()?;
            attempts += 1;
            self.stage("build", "running", format!("./gradlew {} (attempt {attempts})", gradle::task_for(build_type)));
            let me = self.clone();
            let on_line = move |l: &str| me.log("build", l.to_string());
            let (outcome, out) = gradle::build(dir, s, build_type, env.clone(), secrets.clone(), self.cancel.clone(), &on_line).await?;
            full_log.push_str(&format!("\n===== Build attempt {attempts} =====\n{out}"));
            let _ = safe_write(&log_path, full_log.as_bytes());
            if outcome.success {
                self.stage("build", "ok", format!("BUILD SUCCESSFUL in {:.0} s", outcome.duration_ms as f64 / 1000.0));
                break outcome;
            }
            if outcome.cancelled { return Err(AppError::msg("Cancelled")); }
            self.stage("build", "failed", outcome.summary.clone());
            let can_fix = outcome.category == Some(gradle::Category::Code) && attempts <= limit;
            if outcome.category == Some(gradle::Category::Code) {
                for line in crate::explain::plain_errors(&outcome.errors, Some(spec), can_fix) { self.explain("fix", "running", line); }
            } else {
                let p = crate::explain::plain_failure(outcome.category.as_ref(), attempts, &outcome.errors, Some(spec), outcome.timed_out);
                self.explain("build", "failed", format!("{} {}", p.title, p.explanation));
            }
            if !can_fix {
                if outcome.category == Some(gradle::Category::Code) && attempts > limit {
                    notes.push(format!("Stopped after {attempts} build attempts (retry limit {limit})."));
                }
                break outcome;
            }
            self.stage("fix", "running", format!("{} errors in {} files", outcome.errors.len(), outcome.errors_by_file().len()));
            let c = contract(spec);
            let mut changed_any = false;
            for (file, errs) in outcome.errors_by_file() {
                self.check_cancel()?;
                let Ok(path) = inside(dir, &file) else { continue };
                let area = crate::explain::area(&file, Some(spec));
                let (diagnosis, causes) = repair::diagnose(&errs);
                let causes_s: Vec<String> = causes.iter().map(|c| format!("{c:?}")).collect();
                let current = std::fs::read_to_string(&path).unwrap_or_default();
                let entry = |action: &str, detail: String, plain: String| repair::RepairEntry {
                    attempt: attempts, file: file.clone(), area: area.clone(), errors: errs.len(), causes: causes_s.clone(), action: action.into(), detail, plain };

                // Generated files are restored from the specification (e.g. after a hand edit broke them).
                if let Some(gen) = generated.get(&file) {
                    if gen != &current {
                        safe_write(&path, gen.as_bytes())?;
                        changed_any = true;
                        rlog.add(entry("regenerated", "restored the generated version of this file".into(), format!("Restored {area} to its standard version.")));
                    } else {
                        rlog.add(entry("failed", format!("error in an unchanged generated file: {}", errs[0].message), String::new()));
                        self.notice("fix", format!("Error in generated file {file}: {}", errs[0].message));
                    }
                    continue;
                }
                let is_screen = file.contains("/ui/screens/") && file.ends_with("Screen.kt");
                let screen_id = file.rsplit('/').next().unwrap_or("").trim_end_matches("Screen.kt").to_string();
                let screen = if is_screen { spec.screen(&screen_id) } else { None };
                let editable = screen.is_some() || (crate::security::allowed_project_file(&file) && file.ends_with(".kt"));
                if ai.is_none() || !editable {
                    rlog.add(entry("skipped", "no automatic repair available for this file".into(), String::new()));
                    continue;
                }
                let n = per_file_attempts.entry(file.clone()).or_insert(0);
                *n += 1;
                let mut fixed: Option<String> = None;
                if *n <= 3 {
                    self.log("fix", format!("Diagnosis for {file}: {}", causes_s.join(", ")));
                    let msgs = vec![Message::system(prompts::FIX_SYSTEM), Message::user(prompts::fix_user(&file, &diagnosis, &current, &c))];
                    match self.ask(ai.as_ref().unwrap(), "fix", msgs, false).await {
                        Ok(answer) => {
                            let code = extract_code(&answer, "kotlin");
                            let (code, problems) = match screen {
                                Some(sc) => { let r = check_screen(spec, sc, &code); (r.code, r.problems) }
                                None => {
                                    // helper file: keep its package line, check balance only
                                    let (cu, pa) = crate::android::kotlin_check::brace_balance(&code);
                                    let pkg = current.lines().find(|l| l.starts_with("package ")).unwrap_or("").to_string();
                                    let body = if code.contains("package ") || pkg.is_empty() { code.clone() } else { format!("{pkg}\n\n{code}") };
                                    (body, if cu != 0 || pa != 0 { vec!["unbalanced brackets".to_string()] } else { vec![] })
                                }
                            };
                            let h = hash(&code);
                            if code == current || seen.contains(&h) {
                                rlog.add(entry("repeated", "the AI proposed a correction that was already tried; not applied again".into(), String::new()));
                                self.log("fix", format!("{file}: correction already tried; not applying it again."));
                            } else if !problems.is_empty() {
                                rlog.add(entry("rejected", format!("correction rejected: {}", problems.join(" ")), String::new()));
                            } else if let Err(why) = repair::guard(&current, &code) {
                                rlog.add(entry("rejected", format!("correction rejected: {why}"), String::new()));
                                self.log("fix", format!("{file}: correction rejected — {why}"));
                                self.explain("fix", "running", format!("A proposed repair for {area} would have removed features, so I didn't use it."));
                            } else {
                                seen.insert(h);
                                fixed = Some(code);
                            }
                        }
                        Err(e) => { if self.cancelled() { return Err(e); } self.notice("fix", format!("AI error: {e}")); }
                    }
                }
                seen.insert(hash(&current));
                match fixed {
                    Some(code) => {
                        safe_write(&path, code.as_bytes())?;
                        changed_any = true;
                        rlog.add(entry("fixed", format!("AI correction applied ({})", causes_s.join(", ")), format!("Repaired {area}.")));
                    }
                    None => {
                        if let Some(fb) = fallbacks.remove(&file) {
                            if fb != current {
                                safe_write(&path, fb.as_bytes())?;
                                changed_any = true;
                                let msg = format!("{screen_id}Screen: the AI version did not compile; restored the previous working version.");
                                self.notice("fix", msg.clone());
                                self.explain("fix", "warning", format!("The AI's version of {area} kept failing, so I put back the last working version."));
                                notes.push(msg);
                                rlog.add(entry("restored", "restored the last working version".into(), format!("Restored the last working version of {area}.")));
                                if let Some(r) = reports.iter_mut().find(|r| r.id == screen_id) {
                                    r.source = "baseline-fallback".into();
                                    r.complete = spec.screen(&screen_id).map(|x| baseline_is_complete(&x.kind)).unwrap_or(false);
                                    r.notes.push("AI version did not compile; standard/previous version used".into());
                                }
                            }
                        }
                    }
                }
            }
            if !changed_any {
                self.stage("fix", "failed", "No new correction could be applied");
                notes.push("Automatic correction could not make further progress.".into());
                break outcome;
            }
            self.stage("fix", "ok", "Corrections applied; rebuilding");
            let _ = history::commit(dir, s, &format!("Automatic build fix (attempt {attempts})")).await;
        };
        rlog.save(dir);

        let duration = t0.elapsed().as_millis();
        let mut report = BuildReport {
            status: "FAILED".into(), project_id: project_id.into(), project_dir: dir.to_string_lossy().into(), build_id: build_id.clone(),
            message: outcome.summary.clone(), attempts, delivery: None, validation: None, screens: reports.clone(),
            features: feature_report(spec, &reports), tests: vec![], errors: outcome.errors.clone(),
            log_path: Some(log_path.to_string_lossy().into()), notes: notes.clone(),
            plain: None, repairs: rlog.summary(), repair_log: rlog.entries.clone(),
            project_checks: pre.checks.clone(), risks: pre.risks.clone(),
            quality: project_check::quality_level(outcome.success, false, None, None), model: model_used.clone(),
            security: security_score::score(spec, &pre.checks),
        };
        let ai_screens = reports.iter().filter(|r| r.source == "ai").count() as i64;
        let fb_screens = reports.iter().filter(|r| r.source == "baseline-fallback").count() as i64;
        let fix_rounds = attempts.saturating_sub(1) as i64;
        let mut row = BuildRow {
            id: build_id, project_id: project_id.into(), project_name: spec.name.clone(), started: started.to_rfc3339(),
            finished: Some(chrono::Local::now().to_rfc3339()), duration_ms: duration as i64, build_type: build_type.into(), status: "FAILED".into(),
            apk_path: None, apk_size: 0, log_path: report.log_path.clone(), validation: json!({}), attempts: attempts as i64, message: outcome.summary.clone(),
        };

        if !outcome.success {
            // keep the failure log next to the builds too
            let out = s.builds_dir.join(safe_name(&spec.name));
            if std::fs::create_dir_all(&out).is_ok() {
                let p = out.join("build-failed.log");
                if safe_write(&p, full_log.as_bytes()).is_ok() { report.log_path = Some(p.to_string_lossy().into()); row.log_path = report.log_path.clone(); }
            }
            report.plain = Some(crate::explain::plain_failure(outcome.category.as_ref(), attempts, &outcome.errors, Some(spec), outcome.timed_out));
            self.db.insert_build(&row)?;
            self.db.set_build_model(&row.id, &model_used, ai_screens, fb_screens, fix_rounds)?;
            self.db.set_project_status(project_id, "FAILED", None)?;
            self.ev("done", "build", "failed", outcome.summary.clone(), serde_json::to_value(&report)?);
            return Ok(report);
        }
        let built = outcome.apk.clone().unwrap();

        // Optional verification tasks
        if s.run_unit_tests {
            self.log("apk", "Running unit tests (testDebugUnitTest)");
            let (ok, _) = gradle::run_task(dir, s, "testDebugUnitTest", self.cancel.clone()).await?;
            report.tests.push(apk::Check { name: "Unit tests".into(), status: if ok { "passed" } else { "failed" }.into(), detail: "testDebugUnitTest".into() });
            self.log("apk", format!("[{}] Unit tests (testDebugUnitTest)", if ok { "passed" } else { "failed" }));
        } else {
            report.tests.push(apk::Check { name: "Unit tests".into(), status: "skipped".into(), detail: "Not enabled (Settings > Build)".into() });
        }
        if s.run_lint {
            self.log("apk", "Running Android lint (lintDebug)");
            let (ok, _) = gradle::run_task(dir, s, "lintDebug", self.cancel.clone()).await?;
            report.tests.push(apk::Check { name: "Android lint".into(), status: if ok { "passed" } else { "failed" }.into(), detail: "lintDebug".into() });
            self.log("apk", format!("[{}] Android lint (lintDebug)", if ok { "passed" } else { "failed" }));
        } else {
            report.tests.push(apk::Check { name: "Android lint".into(), status: "skipped".into(), detail: "Not enabled (Settings > Build)".into() });
        }
        report.tests.push(apk::Check { name: "Emulator launch test".into(), status: "skipped".into(), detail: "Not run automatically; use 'Test on device/emulator' on the result screen".into() });
        report.tests.push(apk::Check { name: "Manual device testing".into(), status: "skipped".into(), detail: "Not performed".into() });

        self.stage("apk", "running", "Validating the APK with Android build tools");
        let mut v = apk::validate(&built, &spec.package, s).await;
        let spec_checks = project_check::check_apk_against_spec(&v.info, spec);
        if spec_checks.iter().any(|c| c.status == "failed") { v.valid = false; }
        v.checks.extend(spec_checks);
        for c in &v.checks { self.log("apk", format!("[{}] {} {}", c.status, c.name, c.detail)); }
        report.validation = Some(v.clone());
        row.validation = serde_json::to_value(&v)?;
        if !v.valid {
            let failed: Vec<String> = v.checks.iter().filter(|c| c.status == "failed" || (c.status == "skipped" && !c.name.starts_with("JAR")))
                .map(|c| format!("{}: {}", c.name, c.detail)).collect();
            report.message = format!("The build produced a file, but it could not be verified as a valid APK:\n{}", failed.join("\n"));
            self.stage("apk", "failed", report.message.clone());
            let privacy_failed: Vec<String> = v.checks.iter().filter(|c| c.status == "failed" && (c.name.starts_with("No internet") || c.name.starts_with("Not included in backups") || c.name.starts_with("No trackers")))
                .map(|c| format!("{} ({})", c.name, c.detail)).collect();
            report.plain = Some(if !privacy_failed.is_empty() {
                crate::explain::Plain {
                    title: "The app doesn't meet your privacy settings".into(),
                    explanation: format!("The app was built, but the check of the finished app file found a problem with your security and privacy choices, so I'm not offering it for download: {}.", privacy_failed.join("; ")),
                    what_you_can_do: vec!["Press “Try again”. If it happens again, open “Technical details” and report it — this should never happen with the generated code.".into()],
                }
            } else {
                crate::explain::Plain {
                    title: "The app file could not be confirmed as a valid Android app".into(),
                    explanation: "The app was built, but the final checks of the app file did not pass, so I'm not offering it for download. This is usually caused by incomplete Android tools.".into(),
                    what_you_can_do: vec!["Run ./setup-check.sh to check the Android tools, then press “Try again”.".into()],
                }
            });
            report.quality = project_check::quality_level(true, false, None, None);
            row.message = report.message.clone();
            self.db.insert_build(&row)?;
            self.db.set_build_model(&row.id, &model_used, ai_screens, fb_screens, fix_rounds)?;
            self.db.set_project_status(project_id, "FAILED", None)?;
            self.ev("done", "apk", "failed", report.message.clone(), serde_json::to_value(&report)?);
            return Ok(report);
        }
        self.stage("apk", "ok", format!("{} · {} · {}", v.info.package, v.info.version_name, if v.info.debug_signed { "debug-signed" } else { "release-signed" }));

        self.stage("delivery", "running", "Copying the APK to the builds folder");
        let d = deliver::deliver(&s.builds_dir, dir, spec, &built, build_type, &v, &full_log, duration, attempts, true, &notes)?;
        row.status = "SUCCESS".into();
        row.apk_path = Some(d.apk_path.clone());
        row.apk_size = d.apk_size as i64;
        row.log_path = Some(d.build_log.clone());
        row.message = "Valid APK produced and verified".into();
        self.db.insert_build(&row)?;
        self.db.set_build_model(&row.id, &model_used, ai_screens, fb_screens, fix_rounds)?;
        let unit = report.tests.iter().find(|t| t.name == "Unit tests").and_then(|t| match t.status.as_str() { "passed" => Some(true), "failed" => Some(false), _ => None });
        report.quality = project_check::quality_level(true, true, unit, None);
        report.security = security_score::score(spec, &v.checks);
        self.db.set_project_status(project_id, "SUCCESS", Some(&d.apk_path))?;
        report.status = "SUCCESS".into();
        report.message = format!("{} is ready: {}", d.app_name, d.apk_file);
        report.log_path = Some(d.build_log.clone());
        report.delivery = Some(d);
        let _ = history::commit(dir, s, &format!("Successful {build_type} build")).await;
        self.stage("delivery", "ok", report.message.clone());
        self.ev("done", "delivery", "ok", report.message.clone(), serde_json::to_value(&report)?);
        Ok(report)
    }
}

fn feature_report(spec: &AppSpec, screens: &[ScreenReport]) -> Vec<Value> {
    spec.features.iter().map(|f| {
        let related: Vec<&ScreenReport> = screens.iter().filter(|s| f.screens.contains(&s.id)).collect();
        let complete = !related.is_empty() && related.iter().all(|s| s.complete) || related.is_empty() && screens.iter().all(|s| s.complete);
        json!({
            "name": f.name, "description": f.description, "screens": f.screens,
            "status": if complete { "implemented" } else { "incomplete" },
            "detail": related.iter().filter(|s| !s.complete).map(|s| format!("{}: {}", s.title, s.notes.join("; "))).collect::<Vec<_>>(),
        })
    }).chain(spec.external_integrations.iter().map(|i| json!({
        "name": i, "description": "External online service", "screens": [], "status": "not implemented",
        "detail": ["Generated apps work offline and store data locally; connecting to this online service was not implemented."],
    }))).collect()
}

/// True when the description asks for a simple turn-based game the generator now builds directly
/// (tic-tac-toe, guess-the-number, rock-paper-scissors).
pub fn looks_like_simple_game(prompt: &str) -> bool {
    let p = format!(" {} ", prompt.to_lowercase());
    ["tic-tac-toe", "tic tac toe", "tictactoe", "noughts and crosses", "boter kaas",
     "guess the number", "number guess", "guessing game", "getal raden", "raad het getal",
     "rock paper scissors", "rock-paper-scissors", " rps ", "steen papier schaar"]
        .iter().any(|w| p.contains(w))
}

/// True when the description asks for a game with moving graphics, physics or levels, which the
/// generator can not make (it builds data apps and a few simple turn-based games).
pub fn looks_like_game(prompt: &str) -> bool {
    if looks_like_simple_game(prompt) { return false; }
    let p = format!(" {} ", prompt.to_lowercase());
    ["game", "spel ", "spelletje", "platformer", "arcade", "shooter", "racing", "multiplayer", "physics", "sprite"]
        .iter().any(|w| p.contains(w)) && !p.contains("score tracker") && !p.contains("scoreboard")
}

#[cfg(test)]
mod game_tests {
    #[test]
    fn detects_games() {
        assert!(super::looks_like_game("Make a ball rolling game with levels"));
        assert!(super::looks_like_game("Maak een spel waarin je een bal rolt"));
        assert!(!super::looks_like_game("A to-do app with priorities"));
        assert!(!super::looks_like_game("Een klok app met wekker"));
        // simple games we now support must not trigger the "can't make games" warning
        assert!(!super::looks_like_game("a tic-tac-toe game"));
        assert!(!super::looks_like_game("rock paper scissors game vs the phone"));
        assert!(!super::looks_like_game("a number guessing game"));
        assert!(super::looks_like_simple_game("boter kaas en eieren"));
    }
}
