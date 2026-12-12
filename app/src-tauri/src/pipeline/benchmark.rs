//! Model benchmark: measures a local model on the tasks this application really gives it.
//!
//! | Score | How it is measured |
//! |---|---|
//! | Planning | Writes the JSON specification for a fixed app description: valid JSON at the first try, a usable structure (screens, data, list + form per entity), few corrections needed by the normaliser. |
//! | Compose | Extends a real screen of the To-Do template (counter of open tasks + sorting by due date): the result must pass the static checker, keep all features (feature guard) and contain the requested changes. |
//! | Kotlin | Repairs two type errors (Int/Long) in a screen, given the compiler messages. |
//! | Problem solving | Repairs a screen with four different compiler errors (types, an unknown name, a composable called from onClick) without removing features. |
//! | Code quality | From the Compose and repair answers: deductions for static problems, deterministic fixes that were needed, and TODO/placeholder markers. |
//! | Speed | Output tokens per second (exact when the server reports token counts, as Ollama does; estimated otherwise). |
//! | Memory | Memory of the loaded model as reported by Ollama (`/api/ps`), split into GPU and system memory. |
//! | Android build | Optional: two AI-written screens in a real project, built with Gradle (with repairs) and verified with aapt2/apksigner. |
//!
//! Scores are 0–100. They compare models on these tasks only; real build statistics from your own apps are
//! shown next to them.
use crate::ai::{extract_code, extract_json, Ai, Message};
use crate::android::{generic::baseline_screen, kotlin_check::check_screen, scaffold, spec::normalize, spec::UserConfig, templates};
use crate::config::Settings;
use crate::db::Db;
use crate::error::AppResult;
use crate::pipeline::{prompts, repair, Engine};
use serde::Serialize;
use serde_json::{json, Value};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

const PLAN_PROMPT: &str = "A habit tracker: users add habits with a name, a weekly goal and a reminder time, tick them off every day, see their streaks and weekly statistics with a chart, and can switch between light and dark mode.";

#[derive(Debug, Clone, Serialize, Default)]
pub struct Task {
    pub name: String,
    pub score: f64,
    pub seconds: f64,
    pub tokens_per_second: f64,
    pub details: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct BenchmarkResult {
    pub model: String,
    pub provider: String,
    pub planning: f64,
    pub compose: f64,
    pub kotlin: f64,
    pub problem_solving: f64,
    pub code_quality: f64,
    pub tokens_per_second: f64,
    pub tokens_exact: bool,
    pub memory_bytes: u64,
    pub memory_gpu_bytes: u64,
    /// None when the optional build test was not run
    pub android_build: Option<bool>,
    pub android_build_attempts: u32,
    pub overall: f64,
    pub tasks: Vec<Task>,
}

fn timed_stats(ai: &Ai, start: std::time::Instant) -> (f64, f64, bool) {
    let secs = start.elapsed().as_secs_f64();
    let st = ai.last_stats().unwrap_or_default();
    (secs, st.tokens_per_second(), st.exact)
}

/// The broken screen used by the repair tasks, with its compiler messages.
fn broken_screen(code: &str) -> (String, String) {
    let mut c = code.to_string();
    // 1 + 2: type errors (Kotlin)
    c = c.replacen("    var query by remember", "    val openCount: Int = items.size.toLong()\n    var query by remember", 1);
    c = c.replacen("nav.open(Routes.TaskEdit, item.id)", "nav.open(Routes.TaskEdit, item.id.toInt())", 1);
    // 3: unknown name, 4: composable from onClick
    c = c.replacen("            SearchField(", "            TaskSummaryHeader(openCount)\n            SearchField(", 1);
    c = c.replacen("IconButton(onClick = { toDelete = item })", "IconButton(onClick = { ConfirmDialog(title = \"Delete?\", text = \"\", onConfirm = { AppData.tasks.delete(item.id) }, onDismiss = {}) })", 1);
    let line = |needle: &str| c.lines().position(|l| l.contains(needle)).map(|i| i + 1).unwrap_or(0);
    let errors = format!(
        "line {}: Type mismatch: inferred type is Long but Int was expected\nline {}: Type mismatch: inferred type is Int but Long was expected\nline {}: Unresolved reference 'TaskSummaryHeader'.\nline {}: @Composable invocations can only happen from the context of a @Composable function\n",
        line("openCount: Int"), line("item.id.toInt()"), line("TaskSummaryHeader(openCount)"), line("onClick = { ConfirmDialog("));
    (c, errors)
}

impl Engine {
    /// Run the benchmark for `model`. `with_build` adds the real Gradle build test.
    pub async fn benchmark(&self, model: &str, with_build: bool) -> AppResult<BenchmarkResult> {
        let mut s = self.settings.clone();
        s.model = model.to_string();
        s.model_analysis.clear(); s.model_code.clear(); s.model_fix.clear();
        let ai = Ai::from_settings(&s, self.cancel.clone())?;
        let mut res = BenchmarkResult { model: model.into(), provider: s.provider.clone(), ..Default::default() };
        let mut speeds: Vec<(f64, bool)> = vec![];
        let spec = templates::spec("todo", "Benchmark", "com.example.benchmark").expect("todo template");
        let contract = scaffold::contract(&spec);
        let tasks_screen = spec.screen("Tasks").unwrap().clone();
        let baseline = baseline_screen(&spec, &tasks_screen);

        // ---- 1. planning
        self.stage("analysis", "running", format!("Benchmark {model}: planning task"));
        let t0 = std::time::Instant::now();
        let msgs = vec![Message::system(prompts::spec_system()), Message::user(prompts::spec_user(PLAN_PROMPT, "{}", "{}"))];
        let mut task = Task { name: "Planning (JSON specification)".into(), ..Default::default() };
        let answer = self.ask(&ai, "analysis", msgs, true).await?;
        let (secs, tps, exact) = timed_stats(&ai, t0);
        speeds.push((tps, exact));
        let mut score = 0.0;
        match extract_json(&answer) {
            Some(v) => {
                score += 40.0;
                let screens = v["screens"].as_array().map(|a| a.len()).unwrap_or(0);
                let entities = v["entities"].as_array().map(|a| a.len()).unwrap_or(0);
                task.details.push(format!("valid JSON, {screens} screens, {entities} entities"));
                if screens >= 3 { score += 15.0; }
                if entities >= 1 { score += 15.0; }
                let (_, notes) = normalize(&v, &UserConfig::default(), PLAN_PROMPT);
                let corrections = notes.iter().filter(|n| !n.contains("not supported")).count();
                task.details.push(format!("{corrections} correction(s) needed by the normaliser"));
                score += (30.0 - corrections as f64 * 6.0).max(0.0);
            }
            None => task.details.push("no valid JSON".into()),
        }
        task.score = score; task.seconds = secs; task.tokens_per_second = tps;
        res.planning = score;
        res.tasks.push(task);
        self.check_cancel()?;

        // ---- 2. compose
        self.stage("implementation", "running", format!("Benchmark {model}: Compose task"));
        let t0 = std::time::Instant::now();
        let mut s2 = spec.clone();
        s2.screens.iter_mut().find(|x| x.id == "Tasks").unwrap().description =
            "Show at the top how many tasks are still open, and sort the list by due date (soonest first) instead of creation date.".into();
        let msgs = vec![Message::system(prompts::SCREEN_SYSTEM), Message::user(prompts::screen_user(&s2, "Tasks", &contract, &baseline))];
        let answer = self.ask(&ai, "implementation", msgs, false).await?;
        let (secs, tps, exact) = timed_stats(&ai, t0);
        speeds.push((tps, exact));
        let r = check_screen(&spec, &tasks_screen, &extract_code(&answer, "kotlin"));
        let mut task = Task { name: "Compose screen".into(), seconds: secs, tokens_per_second: tps, ..Default::default() };
        let mut score = 0.0;
        if r.problems.is_empty() { score += 40.0; } else { task.details.push(format!("static problems: {}", r.problems.join(" "))); }
        match repair::guard(&baseline, &r.code) { Ok(()) => score += 20.0, Err(e) => task.details.push(e) }
        if r.code.contains("sortedBy") && r.code.contains("dueDate") { score += 20.0; } else { task.details.push("sorting by due date missing".into()); }
        if regex::Regex::new(r"count\s*\{[^}]*!\s*it\.done").unwrap().is_match(&r.code) || r.code.contains("filterNot { it.done }") || r.code.contains("filter { !it.done }") {
            score += 20.0;
        } else { task.details.push("open-task counter not found".into()); }
        let mut quality = 100.0 - 25.0 * r.problems.len() as f64 - 10.0 * r.fixes.len() as f64 - 25.0 * r.incomplete.len() as f64;
        task.details.push(format!("{} automatic fix(es) needed", r.fixes.len()));
        task.score = score;
        res.compose = score;
        res.tasks.push(task);
        self.check_cancel()?;

        // ---- 3 + 4. repair (Kotlin + problem solving)
        self.stage("fix", "running", format!("Benchmark {model}: repair task"));
        let t0 = std::time::Instant::now();
        let (broken, errors) = broken_screen(&baseline);
        let rel = scaffold::screen_file(&spec, "Tasks");
        let msgs = vec![Message::system(prompts::FIX_SYSTEM), Message::user(prompts::fix_user(&rel, &errors, &broken, &contract))];
        let answer = self.ask(&ai, "fix", msgs, false).await?;
        let (secs, tps, exact) = timed_stats(&ai, t0);
        speeds.push((tps, exact));
        let r = check_screen(&spec, &tasks_screen, &extract_code(&answer, "kotlin"));
        let code = crate::android::kotlin_check::strip_strings_and_comments(&r.code);
        let mut task = Task { name: "Repair (4 compiler errors)".into(), seconds: secs, tokens_per_second: tps, ..Default::default() };
        let type1 = !regex::Regex::new(r"openCount\s*:\s*Int\s*=\s*items\.size\.toLong\(\)").unwrap().is_match(&code);
        let type2 = !code.contains("item.id.toInt()");
        let unknown = !code.contains("TaskSummaryHeader(") || code.contains("fun TaskSummaryHeader(");
        let composable = !regex::Regex::new(r"onClick\s*=\s*\{\s*ConfirmDialog\(").unwrap().is_match(&code);
        let fixed = [type1, type2, unknown, composable].iter().filter(|x| **x).count();
        task.details.push(format!("{fixed} of 4 errors fixed"));
        let guard_ok = match repair::guard(&baseline, &r.code) { Ok(()) => true, Err(e) => { task.details.push(e); false } };
        if !r.problems.is_empty() { task.details.push(format!("static problems: {}", r.problems.join(" "))); }
        res.kotlin = ((type1 as u8 + type2 as u8) as f64 / 2.0 * 100.0).round();
        res.problem_solving = (fixed as f64 * 15.0 + if guard_ok { 20.0 } else { 0.0 } + if r.problems.is_empty() { 20.0 } else { 0.0 }).min(100.0);
        task.score = res.problem_solving;
        quality = (quality + (100.0 - 25.0 * r.problems.len() as f64 - 10.0 * r.fixes.len() as f64 - 25.0 * r.incomplete.len() as f64)) / 2.0;
        res.code_quality = quality.clamp(0.0, 100.0).round();
        res.tasks.push(task);

        // ---- speed + memory
        res.tokens_exact = speeds.iter().all(|(_, e)| *e);
        let valid: Vec<f64> = speeds.iter().map(|(t, _)| *t).filter(|t| *t > 0.0).collect();
        res.tokens_per_second = if valid.is_empty() { 0.0 } else { (valid.iter().sum::<f64>() / valid.len() as f64 * 10.0).round() / 10.0 };
        if s.provider == "ollama" {
            if let Ok(models) = crate::ai::ollama::loaded(&s.ollama_url).await {
                if let Some((_, size, vram)) = models.into_iter().find(|(n, _, _)| n == model || n.starts_with(&format!("{model}:")) || model.starts_with(n.as_str())) {
                    res.memory_bytes = size;
                    res.memory_gpu_bytes = vram;
                }
            }
        }
        self.check_cancel()?;

        // ---- optional real Android build
        if with_build {
            self.stage("build", "running", format!("Benchmark {model}: real Android build"));
            let (ok, attempts) = self.benchmark_build(&s, model).await?;
            res.android_build = Some(ok);
            res.android_build_attempts = attempts;
        }
        let mut parts = vec![res.planning, res.compose, res.kotlin, res.problem_solving, res.code_quality];
        if let Some(b) = res.android_build { parts.push(if b { 100.0 } else { 0.0 }); }
        res.overall = (parts.iter().sum::<f64>() / parts.len() as f64).round();
        self.db.save_benchmark(model, &s.provider, &serde_json::to_value(&res)?)?;
        self.stage("delivery", "ok", format!("Benchmark of {model} finished: overall {}", res.overall));
        Ok(res)
    }

    /// Two AI-written screens in a scratch project, real Gradle build with repairs, verified APK.
    /// Uses its own database and folders, so nothing appears in "My Applications" or the builds folder.
    async fn benchmark_build(&self, s: &Settings, model: &str) -> AppResult<(bool, u32)> {
        let base = crate::paths::data_dir().join("benchmarks").join(crate::security::safe_name(model));
        let _ = std::fs::remove_dir_all(&base);
        let mut s2 = s.clone();
        s2.projects_dir = base.join("projects");
        s2.builds_dir = base.join("builds");
        s2.retry_limit = 3;
        s2.auto_fix = true;
        s2.run_unit_tests = false;
        s2.run_lint = false;
        std::fs::create_dir_all(&base)?;
        let eng = Engine {
            settings: s2, db: Arc::new(Db::open(&base.join("bench.sqlite"))?),
            emit: self.emit.clone(), job: self.job.clone(), cancel: self.cancel.clone(),
        };
        std::fs::create_dir_all(&eng.settings.projects_dir)?;
        let mut spec = templates::spec("todo", "Bench Todo", "com.example.benchtodo").expect("todo template");
        // the AI writes only two screens (Dashboard, Tasks) to keep the test short
        let id = uuid::Uuid::new_v4().to_string();
        let dir = eng.project_dir_for(&spec, None)?;
        scaffold::write_project(&dir, &spec, &eng.settings.sdk_dir, &crate::paths::wrapper_template_dir(), true)?;
        eng.save_project_row(&id, &dir, &spec, "benchmark", "generating")?;
        let ai = Ai::from_settings(&eng.settings, Arc::new(AtomicBool::new(false)))?;
        let mut fallbacks = std::collections::HashMap::new();
        let mut reports = vec![];
        for sid in ["Dashboard", "Tasks"] {
            let sc = spec.screen(sid).unwrap().clone();
            let rel = scaffold::screen_file(&spec, sid);
            let baseline = baseline_screen(&spec, &sc);
            fallbacks.insert(rel.clone(), baseline.clone());
            let source = match eng.implement_screen(&ai, &spec, sid, &baseline).await {
                Ok((code, _, _)) => { crate::security::safe_write(&dir.join(&rel), code.as_bytes())?; "ai" }
                Err(_) => "baseline-fallback",
            };
            reports.push(crate::pipeline::ScreenReport { id: sid.into(), title: sc.title.clone(), source: source.into(), complete: true, notes: vec![] });
        }
        spec.name = "Bench Todo".into();
        let report = eng.build_and_deliver(&id, &dir, &spec, "debug", true, fallbacks, reports, vec![]).await?;
        let ai_kept = report.screens.iter().all(|r| r.source != "baseline-fallback");
        Ok((report.status == "SUCCESS" && ai_kept, report.attempts))
    }
}

pub fn result_json(r: &BenchmarkResult) -> Value { json!(r) }

#[cfg(test)]
mod tests {
    #[test]
    fn broken_screen_injects_four_errors() {
        let spec = crate::android::templates::spec("todo", "", "").unwrap();
        let base = crate::android::generic::baseline_screen(&spec, spec.screen("Tasks").unwrap());
        let (broken, errors) = super::broken_screen(&base);
        assert!(broken.contains("items.size.toLong()"));
        assert!(broken.contains("item.id.toInt()"));
        assert!(broken.contains("TaskSummaryHeader(openCount)"));
        assert!(broken.contains("onClick = { ConfirmDialog("));
        assert_eq!(errors.lines().count(), 4);
        assert!(!errors.contains("line 0:"), "{errors}");
    }
}
