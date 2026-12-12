//! Intelligent self-repair support:
//!
//! * **Diagnosis** — every compiler error gets a probable cause (`explain::classify`) and the model receives
//!   cause-specific instructions instead of only the raw message.
//! * **Feature guard** — a "fix" is rejected when it makes the code compile by removing functionality that was
//!   there before: data operations (add/update/delete…), navigation targets, or most of the interactive elements.
//! * **Repair log** — every attempt is recorded (`.las/repair-log.json`) with the errors, the diagnosis, what was
//!   done and why, in technical and in plain words.
use crate::explain::{classify, repair_hint, Cause};
use crate::pipeline::gradle::BuildError;
use regex::Regex;
use serde::Serialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// What a piece of screen code *does*, for comparing before/after a repair.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Fingerprint {
    /// e.g. "tasks.add", "tasks.delete"
    pub data_ops: BTreeSet<String>,
    /// Routes.X used in navigation calls
    pub routes: BTreeSet<String>,
    /// onClick / onCheckedChange / onValueChange / … handlers
    pub interactions: usize,
    /// text fields, switches, checkboxes
    pub inputs: usize,
}

pub fn fingerprint(code: &str) -> Fingerprint {
    let clean = crate::android::kotlin_check::strip_strings_and_comments(code);
    let data = Regex::new(r"AppData\.(\w+)\.(add|update|upsert|delete|clear|setThemeMode|setNotifications|putString|register|login|logout)\b").unwrap();
    let routes = Regex::new(r"Routes\.(\w+)").unwrap();
    let inter = Regex::new(r"\b(onClick|onCheckedChange|onValueChange|onSelectionChange|onDismissRequest|onConfirm)\s*=").unwrap();
    let inputs = Regex::new(r"\b(OutlinedTextField|TextField|NumberField|SearchField|Switch|Checkbox|RadioButton|Slider)\s*\(").unwrap();
    Fingerprint {
        data_ops: data.captures_iter(&clean).map(|c| format!("{}.{}", &c[1], &c[2])).collect(),
        routes: routes.captures_iter(&clean).map(|c| c[1].to_string()).collect(),
        interactions: inter.find_iter(&clean).count(),
        inputs: inputs.find_iter(&clean).count(),
    }
}

/// Ok when `after` keeps the functionality of `before`; otherwise a description of what would be lost.
pub fn guard(before: &str, after: &str) -> Result<(), String> {
    let b = fingerprint(before);
    let a = fingerprint(after);
    let mut lost = vec![];
    let ops: Vec<&String> = b.data_ops.difference(&a.data_ops).collect();
    if !ops.is_empty() { lost.push(format!("data operations {}", ops.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "))); }
    let routes: Vec<&String> = b.routes.difference(&a.routes).collect();
    if !routes.is_empty() { lost.push(format!("navigation to {}", routes.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", "))); }
    // Small refactorings are fine; losing more than 40 % of the interactive elements is not.
    if b.interactions >= 3 && (a.interactions as f64) < b.interactions as f64 * 0.6 {
        lost.push(format!("interactive elements ({} → {})", b.interactions, a.interactions));
    }
    if b.inputs >= 2 && (a.inputs as f64) < b.inputs as f64 * 0.6 {
        lost.push(format!("input fields ({} → {})", b.inputs, a.inputs));
    }
    if lost.is_empty() { Ok(()) } else { Err(format!("the correction would remove {}", lost.join("; "))) }
}

/// Errors of one file, with diagnosis, formatted for the repair prompt.
pub fn diagnose(errors: &[BuildError]) -> (String, BTreeSet<Cause>) {
    let mut causes = BTreeSet::new();
    let mut text = String::new();
    for e in errors.iter().take(25) {
        let c = classify(&e.message);
        causes.insert(c);
        text.push_str(&format!("line {}: {}   [probable cause: {:?}]\n", e.line.unwrap_or(0), e.message, c));
    }
    if errors.len() > 25 { text.push_str(&format!("… and {} more errors\n", errors.len() - 25)); }
    text.push_str("\nHOW TO FIX:\n");
    for c in &causes { text.push_str(&format!("- {}\n", repair_hint(*c))); }
    (text, causes)
}

#[derive(Debug, Clone, Serialize)]
pub struct RepairEntry {
    pub attempt: u32,
    pub file: String,
    /// Part of the app in plain words ("the “Tasks” screen")
    pub area: String,
    pub errors: usize,
    pub causes: Vec<String>,
    /// fixed | rejected | repeated | restored | regenerated | skipped | failed
    pub action: String,
    pub detail: String,
    /// One sentence for non-programmers.
    pub plain: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct RepairLog {
    pub entries: Vec<RepairEntry>,
}

impl RepairLog {
    pub fn add(&mut self, e: RepairEntry) { self.entries.push(e); }

    pub fn save(&self, project: &Path) {
        let p = project.join(".las/repair-log.json");
        // keep previous builds' entries too (last 500)
        let mut all: Vec<serde_json::Value> = std::fs::read_to_string(&p).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
        let stamp = chrono::Local::now().to_rfc3339();
        for e in &self.entries {
            let mut v = serde_json::to_value(e).unwrap_or_default();
            v["time"] = serde_json::Value::String(stamp.clone());
            all.push(v);
        }
        if all.len() > 500 { all.drain(..all.len() - 500); }
        let _ = crate::security::safe_write(&p, serde_json::to_string_pretty(&all).unwrap_or_default().as_bytes());
    }

    /// Plain-language summary per part of the app (for the result screen).
    pub fn summary(&self) -> Vec<String> {
        let mut by: BTreeMap<String, (usize, usize, bool)> = BTreeMap::new();
        for e in &self.entries {
            let x = by.entry(e.area.clone()).or_default();
            if e.action == "fixed" || e.action == "regenerated" { x.0 += 1; }
            if e.action == "restored" { x.2 = true; }
            x.1 += 1;
        }
        by.into_iter().map(|(area, (fixed, _, restored))| {
            if restored { format!("{area}: the AI's version kept failing, so the last working version was restored.") }
            else if fixed > 0 { format!("{area}: repaired automatically ({fixed} round{}).", if fixed == 1 { "" } else { "s" }) }
            else { format!("{area}: could not be repaired automatically.") }
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BEFORE: &str = r#"
        val tasks by AppData.tasks.items.collectAsState()
        Checkbox(checked = t.done, onCheckedChange = { AppData.tasks.update(t.copy(done = it)) })
        IconButton(onClick = { AppData.tasks.delete(t.id) }) { }
        FloatingActionButton(onClick = { nav.open(Routes.TaskEdit) }) { }
        OutlinedTextField(value = q, onValueChange = { q = it })
    "#;

    #[test]
    fn guard_rejects_stripped_features() {
        let stripped = r#"
            val tasks by AppData.tasks.items.collectAsState()
            Checkbox(checked = t.done, onCheckedChange = { AppData.tasks.update(t.copy(done = it)) })
            OutlinedTextField(value = q, onValueChange = { q = it })
        "#;
        let err = guard(BEFORE, stripped).unwrap_err();
        assert!(err.contains("tasks.delete") && err.contains("TaskEdit"), "{err}");
        // a real fix that keeps everything passes
        let fixed = BEFORE.replace("t.id", "t.id.toLong()");
        assert!(guard(BEFORE, &fixed).is_ok());
        // strings and comments do not count
        let fake = format!("{}\n// AppData.tasks.delete\nval s = \"Routes.TaskEdit\"", stripped);
        assert!(guard(BEFORE, &fake).is_err());
    }

    #[test]
    fn diagnosis_adds_hints() {
        let errs = vec![BuildError { file: None, line: Some(4), column: None, message: "Type mismatch: inferred type is Int but Long was expected".into() }];
        let (text, causes) = diagnose(&errs);
        assert!(causes.contains(&Cause::WrongType));
        assert!(text.contains("Ids and dates are Long"));
    }

    #[test]
    fn summary_is_plain() {
        let mut log = RepairLog::default();
        log.add(RepairEntry { attempt: 1, file: "x".into(), area: "the “Tasks” screen".into(), errors: 2, causes: vec![], action: "fixed".into(), detail: String::new(), plain: String::new() });
        assert_eq!(log.summary(), vec!["the “Tasks” screen: repaired automatically (1 round)."]);
    }
}
