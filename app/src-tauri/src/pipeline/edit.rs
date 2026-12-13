//! AI modifications of an existing project ("Add a statistics screen", "Make the primary color blue").
//! The AI plans the change as an updated spec plus per-screen instructions; deterministic files are
//! regenerated from the spec, only affected screens are rewritten, and everything is committed to git.
use super::{history, prompts, Engine, ScreenReport};
use crate::ai::{extract_code, Message};
use crate::android::generic::{baseline_is_complete, baseline_screen};
use crate::android::kotlin_check::check_screen;
use crate::android::scaffold::{contract, screen_file, write_project};
use crate::android::spec::{revalidate, AppSpec};
use crate::error::{AppError, AppResult};
use crate::paths;
use crate::security::{inside, safe_write};
use serde::Serialize;
use serde_json::Value;
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Serialize)]
pub struct EditResult {
    pub summary: String,
    pub answer: String,
    pub changed_files: Vec<String>,
    pub screens: Vec<ScreenReport>,
    pub commit: Option<String>,
    pub notes: Vec<String>,
    pub fallbacks: HashMap<String, String>,
}

pub fn load_spec(dir: &Path) -> AppResult<AppSpec> {
    let t = std::fs::read_to_string(dir.join(".las/spec.json")).map_err(|_| AppError::msg("This project has no .las/spec.json (not created by Local Android Studio)."))?;
    Ok(serde_json::from_str(&t)?)
}

impl Engine {
    /// Compiler errors of the last build of a project, if that build failed.
    pub fn last_build_errors(&self, project_id: &str, dir: &Path) -> Vec<crate::pipeline::gradle::BuildError> {
        let Ok(builds) = self.db.builds(Some(project_id), 1) else { return vec![] };
        let Some(b) = builds.first() else { return vec![] };
        if b.status != "FAILED" { return vec![]; }
        let Some(log) = b.log_path.as_ref().and_then(|p| std::fs::read_to_string(p).ok()) else { return vec![] };
        // only the last attempt matters
        let last = log.rsplit("===== Build attempt").next().unwrap_or(&log).to_string();
        let rr = crate::runner::RunResult { code: Some(1), output: last, timed_out: false, cancelled: false };
        crate::pipeline::gradle::analyze(dir, &rr).errors
    }

    pub async fn modify(&self, project_id: &str, request: &str) -> AppResult<EditResult> {
        let row = self.db.project(project_id)?.ok_or_else(|| AppError::msg("Unknown project"))?;
        let dir = std::path::PathBuf::from(&row.path);
        let old = load_spec(&dir)?;
        let ai = self.ai_for("analysis")?;
        let code_ai = self.ai_for("code")?;
        self.stage("analysis", "running", "Planning the change");
        let screens: Vec<String> = old.screens.iter().map(|s| format!("{} ({}, {})", s.id, s.kind, s.title)).collect();
        // Errors of the most recent failed build, so "fix the build errors" works.
        let last_errors = self.last_build_errors(project_id, &dir);
        let err_text: String = last_errors.iter().take(30).map(|e| format!("{}:{} {}\n", e.file.clone().unwrap_or_default(), e.line.unwrap_or(0), e.message)).collect();
        let plan = self.ask_json(&ai, "analysis", vec![
            Message::system(prompts::EDIT_PLAN_SYSTEM),
            Message::user(format!("CURRENT SPECIFICATION:\n{}\n\nSCREENS: {}\n{}\nUSER REQUEST: {request}", serde_json::to_string(&old)?, screens.join(", "),
                if err_text.is_empty() { String::new() } else { format!("\nERRORS OF THE LAST BUILD:\n{err_text}") })),
        ]).await?;
        let summary = plan["summary"].as_str().unwrap_or("").to_string();
        let answer = plan["answer"].as_str().unwrap_or("").to_string();
        self.stage("analysis", "ok", if summary.is_empty() { "Plan ready".to_string() } else { summary.clone() });

        let mut notes = vec![];
        let mut spec = old.clone();
        if let Some(new) = plan.get("spec").filter(|v| v.is_object()) {
            // merge: fields the model left out keep their old value
            let mut merged = serde_json::to_value(&old)?;
            if let (Some(m), Some(n)) = (merged.as_object_mut(), new.as_object()) {
                for (k, v) in n { if !v.is_null() { m.insert(k.clone(), v.clone()); } }
            }
            // keep the package: changing it would make a different app
            merged["package"] = Value::String(old.package.clone());
            match serde_json::from_value::<AppSpec>(merged.clone()) {
                Ok(s) => { let (s2, n) = revalidate(&s); spec = s2; notes.extend(n); }
                Err(_) => {
                    let cfg = crate::android::spec::UserConfig { package: old.package.clone(), design: Some(old.design.clone()), ..Default::default() };
                    let (s2, n) = crate::android::spec::normalize(&merged, &cfg, request);
                    spec = s2;
                    notes.extend(n);
                }
            }
            // keep the design unless colors/style were part of the plan
            if new.get("design").is_none() { spec.design = old.design.clone(); }
        }

        let mut changed = vec![];
        let mut fallbacks = HashMap::new();
        let mut reports = vec![];
        if spec != old {
            self.stage("project", "running", "Updating the project from the new specification");
            for s in &spec.screens {
                let rel = screen_file(&spec, &s.id);
                if let Ok(cur) = std::fs::read_to_string(dir.join(&rel)) { fallbacks.insert(rel, cur); }
            }
            changed = write_project(&dir, &spec, &self.settings.sdk_dir, &paths::wrapper_template_dir(), false)?;
            self.stage("project", "ok", format!("{} files regenerated", changed.len()));
        }
        // new screens: implement with AI
        let new_ids: Vec<String> = spec.screens.iter().filter(|s| old.screen(&s.id).is_none()).map(|s| s.id.clone()).collect();
        let mut modify: Vec<(String, String)> = plan["modify"].as_array().cloned().unwrap_or_default().iter().filter_map(|m| {
            let id = m["screen"].as_str()?.trim_end_matches("Screen").to_string();
            spec.screen(&id).is_some().then(|| (id, m["instructions"].as_str().unwrap_or(request).to_string()))
        }).collect();
        modify.retain(|(id, _)| !new_ids.contains(id));
        // Screens with compiler errors from the last build are always included, with the exact errors.
        let wants_fix = { let r = request.to_lowercase(); ["fix", "error", "build", "compile", "repair", "fout", "herstel"].iter().any(|k| r.contains(k)) };
        if wants_fix {
            for e in &last_errors {
                let Some(f) = &e.file else { continue };
                if !f.contains("/ui/screens/") { continue; }
                let id = f.rsplit('/').next().unwrap_or("").trim_end_matches("Screen.kt").to_string();
                if spec.screen(&id).is_none() { continue; }
                let line = format!("Fix the compiler error at line {}: {}", e.line.unwrap_or(0), e.message);
                match modify.iter_mut().find(|(m, _)| m == &id) {
                    Some((_, ins)) => { if !ins.contains(&line) { ins.push('\n'); ins.push_str(&line); } }
                    None => modify.push((id, line)),
                }
            }
        }
        if !new_ids.is_empty() || !modify.is_empty() {
            self.stage("implementation", "running", format!("{} new and {} changed screens", new_ids.len(), modify.len()));
        }
        for id in &new_ids {
            self.check_cancel()?;
            let Some(s) = spec.screen(id) else { continue };
            let rel = screen_file(&spec, id);
            let baseline = baseline_screen(&spec, s);
            fallbacks.insert(rel.clone(), baseline.clone());
            self.log("implementation", format!("New screen {id}Screen"));
            match self.implement_screen(&code_ai, &spec, id, &baseline).await {
                Ok((code, n, inc)) => {
                    safe_write(&inside(&dir, &rel)?, code.as_bytes())?;
                    reports.push(ScreenReport { id: id.clone(), title: s.title.clone(), source: "ai".into(), complete: inc.is_empty(), notes: [n, inc].concat() });
                }
                Err(e) => {
                    if self.cancelled() { return Err(e); }
                    reports.push(ScreenReport { id: id.clone(), title: s.title.clone(), source: "baseline-fallback".into(), complete: baseline_is_complete(&s.kind), notes: vec![e.to_string()] });
                }
            }
            changed.push(rel);
        }
        let c = contract(&spec);
        for (id, instructions) in &modify {
            self.check_cancel()?;
            let Some(s) = spec.screen(id) else { continue };
            let rel = screen_file(&spec, id);
            let path = inside(&dir, &rel)?;
            let current = std::fs::read_to_string(&path).unwrap_or_else(|_| baseline_screen(&spec, s));
            fallbacks.entry(rel.clone()).or_insert_with(|| current.clone());
            self.log("implementation", format!("Changing {id}Screen: {instructions}"));
            let msgs = vec![Message::system(prompts::SCREEN_SYSTEM), Message::user(prompts::edit_screen_user(&spec, id, &c, &current, instructions, request))];
            let answer = self.ask(&code_ai, "implementation", msgs, false).await?;
            let r = check_screen(&spec, s, &extract_code(&answer, "kotlin"));
            let guard = crate::pipeline::repair::guard(&current, &r.code);
            let removal_requested = { let q = format!("{request} {instructions}").to_lowercase(); ["remove", "delete", "without", "verwijder", "drop"].iter().any(|k| q.contains(k)) };
            if r.problems.is_empty() && (guard.is_ok() || removal_requested) {
                safe_write(&path, r.code.as_bytes())?;
                changed.push(rel);
                reports.push(ScreenReport { id: id.clone(), title: s.title.clone(), source: "ai".into(), complete: r.incomplete.is_empty(), notes: r.fixes });
            } else {
                let why = if !r.problems.is_empty() { r.problems.join(" ") } else { guard.err().unwrap_or_default() };
                let n = format!("{id}Screen was not changed: the AI's version had problems ({why})");
                self.explain("implementation", "warning", format!("I didn't change the “{}” screen: the new version would have broken or removed parts of it.", s.title));
                self.notice("implementation", n.clone());
                notes.push(n);
                reports.push(ScreenReport { id: id.clone(), title: s.title.clone(), source: "unchanged".into(), complete: true, notes: vec![] });
            }
        }
        if !new_ids.is_empty() || !modify.is_empty() {
            self.stage("implementation", "ok", format!("{} files changed", changed.len()));
        }
        let commit = if changed.is_empty() { None } else {
            history::commit(&dir, &self.settings, &format!("AI: {}", request.chars().take(120).collect::<String>())).await.unwrap_or(None)
        };
        if !changed.is_empty() {
            self.save_project_row(project_id, &dir, &spec, "", "modified")?;
        }
        Ok(EditResult { summary, answer, changed_files: changed, screens: reports, commit, notes, fallbacks })
    }
}
