//! Runs the real Gradle build and turns its output into structured errors.
use crate::config::Settings;
use crate::error::AppResult;
use crate::runner::{run, RunOpts, RunResult};
use crate::security::Program;
use regex::Regex;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, PartialEq)]
pub enum Category {
    /// Errors in project files that the AI can fix.
    Code,
    /// Dependencies could not be downloaded (no internet, proxy, repository down).
    Network,
    /// Android SDK missing, licence not accepted, platform not installed.
    Sdk,
    /// Wrong or missing JDK.
    Jdk,
    /// Out of memory.
    Memory,
    /// Something else in the build configuration.
    Other,
}

#[derive(Debug, Clone, Serialize)]
pub struct BuildError {
    /// Path relative to the project, if the error points to a file.
    pub file: Option<String>,
    pub line: Option<u32>,
    pub column: Option<u32>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BuildOutcome {
    pub success: bool,
    pub category: Option<Category>,
    pub errors: Vec<BuildError>,
    pub summary: String,
    pub apk: Option<PathBuf>,
    pub duration_ms: u128,
    pub timed_out: bool,
    pub cancelled: bool,
}

impl BuildOutcome {
    pub fn errors_by_file(&self) -> BTreeMap<String, Vec<BuildError>> {
        let mut m: BTreeMap<String, Vec<BuildError>> = BTreeMap::new();
        for e in &self.errors {
            if let Some(f) = &e.file {
                m.entry(f.clone()).or_default().push(e.clone());
            }
        }
        m
    }
}

pub fn task_for(build_type: &str) -> &'static str {
    match build_type { "release" => "assembleRelease", "bundle" => "bundleRelease", _ => "assembleDebug" }
}

pub async fn build(
    project: &Path,
    s: &Settings,
    build_type: &str,
    extra_env: Vec<(String, String)>,
    secrets: Vec<String>,
    cancel: Arc<AtomicBool>,
    on_line: &(dyn Fn(&str) + Send + Sync),
) -> AppResult<(BuildOutcome, String)> {
    let mut tasks = vec![task_for(build_type).to_string(), "--console=plain".into(), "--warning-mode=summary".into()];
    if s.offline_gradle { tasks.push("--offline".into()); }
    let start = std::time::Instant::now();
    let res = run(&Program::Gradle { project: project.to_path_buf(), tasks }, s, RunOpts {
        timeout: Duration::from_secs(45 * 60),
        cancel: Some(cancel),
        on_line: Some(on_line),
        extra_env,
        secrets,
        sandbox: s.sandbox_builds,
    }).await?;
    let mut outcome = analyze(project, &res);
    outcome.duration_ms = start.elapsed().as_millis();
    if outcome.success {
        outcome.apk = find_output(project, build_type);
        if outcome.apk.is_none() {
            outcome.success = false;
            outcome.summary = "Gradle reported success, but no output file was found in app/build/outputs.".into();
            outcome.category = Some(Category::Other);
        }
    }
    Ok((outcome, res.output))
}

/// Run an extra verification task (lint / unit tests). Returns (passed, output).
pub async fn run_task(project: &Path, s: &Settings, task: &str, cancel: Arc<AtomicBool>) -> AppResult<(bool, String)> {
    let res = run(&Program::Gradle { project: project.to_path_buf(), tasks: vec![task.into(), "--console=plain".into()] }, s, RunOpts {
        timeout: Duration::from_secs(20 * 60), cancel: Some(cancel), sandbox: s.sandbox_builds, ..Default::default()
    }).await?;
    Ok((res.ok(), res.output))
}

pub fn find_output(project: &Path, build_type: &str) -> Option<PathBuf> {
    let (dir, ext) = match build_type {
        "release" => ("app/build/outputs/apk/release", "apk"),
        "bundle" => ("app/build/outputs/bundle/release", "aab"),
        _ => ("app/build/outputs/apk/debug", "apk"),
    };
    let mut found: Vec<PathBuf> = std::fs::read_dir(project.join(dir)).ok()?
        .flatten().map(|e| e.path())
        .filter(|p| p.extension().map(|x| x == ext).unwrap_or(false))
        .collect();
    // prefer signed over unsigned
    found.sort_by_key(|p| p.to_string_lossy().contains("unsigned"));
    found.into_iter().next()
}

pub fn analyze(project: &Path, res: &RunResult) -> BuildOutcome {
    let out = &res.output;
    let success = res.ok() && out.contains("BUILD SUCCESSFUL");
    let mut errors = vec![];
    let proj = project.canonicalize().unwrap_or_else(|_| project.to_path_buf());
    let rel = |p: &str| -> Option<String> {
        let path = PathBuf::from(p);
        let path = path.canonicalize().unwrap_or(path);
        path.strip_prefix(&proj).ok().map(|r| r.to_string_lossy().to_string())
            .or_else(|| path.strip_prefix(project).ok().map(|r| r.to_string_lossy().to_string()))
    };
    let kt_new = Regex::new(r"^e: file://(/[^:]+):(\d+):(\d+) (.*)$").unwrap();
    let kt_old = Regex::new(r"^e: (/[^:]+\.kts?): \((\d+), (\d+)\): (.*)$").unwrap();
    let aapt = Regex::new(r"^ERROR:\s*(/[^:]+):(\d+): AAPT: (?:error: )?(.*)$").unwrap();
    let aapt2 = Regex::new(r"(/\S+\.xml):(\d+): error: (.*)$").unwrap();
    let manifest = Regex::new(r"(/\S*AndroidManifest\.xml):(\d+):(\d+)-\d+:\d+ Error:\s*(.*)$").unwrap();
    let script = Regex::new(r"^(?:e: )?(?:file://)?(/\S+\.gradle\.kts):(\d+):(\d+): (.*)$").unwrap();
    let lines: Vec<&str> = out.lines().collect();
    for (i, line) in lines.iter().enumerate() {
        let line = line.trim_end();
        let caps = kt_new.captures(line).or_else(|| kt_old.captures(line)).or_else(|| script.captures(line));
        if let Some(c) = caps {
            let mut msg = c[4].to_string();
            // multi-line messages (type mismatch details) continue on indented lines
            for next in lines.iter().skip(i + 1).take(4) {
                if next.starts_with("    ") || next.starts_with('\t') { msg.push('\n'); msg.push_str(next.trim()); } else { break; }
            }
            errors.push(BuildError { file: rel(&c[1]), line: c[2].parse().ok(), column: c[3].parse().ok(), message: msg });
            continue;
        }
        if let Some(c) = manifest.captures(line) {
            errors.push(BuildError { file: rel(&c[1]), line: c[2].parse().ok(), column: c[3].parse().ok(), message: c[4].to_string() });
            continue;
        }
        if let Some(c) = aapt.captures(line).or_else(|| aapt2.captures(line)) {
            let n = c.len();
            errors.push(BuildError { file: rel(&c[1]), line: c[2].parse().ok(), column: None, message: c[n - 1].to_string() });
        }
    }
    // dedupe
    let mut seen = std::collections::HashSet::new();
    errors.retain(|e| seen.insert(format!("{:?}{:?}{}", e.file, e.line, e.message)));

    let what_went_wrong = extract_block(out, "* What went wrong:");
    let lower = out.to_lowercase();
    let category = if success { None } else if !errors.is_empty() && errors.iter().any(|e| e.file.is_some()) {
        Some(Category::Code)
    } else if ["could not resolve", "could not get", "could not download", "unknownhostexception", "no address associated", "connection refused",
        "pkix path", "network is unreachable", "connect timed out", "could not head"].iter().any(|k| lower.contains(k)) {
        Some(Category::Network)
    } else if ["sdk location not found", "failed to find target", "licences for the following sdk", "licenses for the following sdk", "not accepted the license",
        "failed to find build tools", "android_home", "sdk directory"].iter().any(|k| lower.contains(k)) {
        Some(Category::Sdk)
    } else if ["unsupported class file major version", "requires java", "java_home is set to an invalid", "no java runtime", "jdk 17", "toolchain"].iter().any(|k| lower.contains(k)) {
        Some(Category::Jdk)
    } else if ["outofmemoryerror", "java heap space", "daemon disappeared", "metaspace"].iter().any(|k| lower.contains(k)) {
        Some(Category::Memory)
    } else {
        Some(Category::Other)
    };
    let summary = if success {
        "BUILD SUCCESSFUL".into()
    } else if res.timed_out {
        "The build took longer than 45 minutes and was stopped.".into()
    } else if res.cancelled {
        "The build was cancelled.".into()
    } else {
        let hint = match category {
            Some(Category::Network) => "Gradle could not download dependencies. The first build needs internet access to google() and mavenCentral(); later builds can run offline.",
            Some(Category::Sdk) => "The Android SDK is incomplete or its licences are not accepted. Run ./setup-check.sh.",
            Some(Category::Jdk) => "The Java version is not suitable. Install OpenJDK 17 or 21 (Settings > Android > JDK).",
            Some(Category::Memory) => "The build ran out of memory. Close other programs or lower the AI context size.",
            Some(Category::Code) => "Compilation errors in the generated code.",
            _ => "The build failed.",
        };
        if what_went_wrong.is_empty() { hint.to_string() } else { format!("{hint}\n\n{what_went_wrong}") }
    };
    BuildOutcome { success, category, errors, summary, apk: None, duration_ms: 0, timed_out: res.timed_out, cancelled: res.cancelled }
}

fn extract_block(out: &str, marker: &str) -> String {
    let Some(i) = out.find(marker) else { return String::new() };
    let rest = &out[i + marker.len()..];
    let end = rest.find("\n* Try:").or_else(|| rest.find("\n* Exception is:")).unwrap_or(rest.len().min(3000));
    rest[..end].trim().chars().take(3000).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn rr(out: &str, code: i32) -> RunResult { RunResult { code: Some(code), output: out.into(), timed_out: false, cancelled: false } }

    #[test]
    fn parses_kotlin_errors() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("app/src/main/java/a/HomeScreen.kt");
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, "x").unwrap();
        let out = format!("> Task :app:compileDebugKotlin FAILED\ne: file://{}:12:5 Unresolved reference 'foo'.\ne: file://{}:20:1 Type mismatch: inferred type is Int but String was expected\n    detail line\n\nFAILURE: Build failed with an exception.\n\n* What went wrong:\nExecution failed for task ':app:compileDebugKotlin'.\n\n* Try:\n> Run with --stacktrace", f.display(), f.display());
        let o = analyze(d.path(), &rr(&out, 1));
        assert!(!o.success);
        assert_eq!(o.category, Some(Category::Code));
        assert_eq!(o.errors.len(), 2);
        assert_eq!(o.errors[0].file.as_deref(), Some("app/src/main/java/a/HomeScreen.kt"));
        assert_eq!(o.errors[0].line, Some(12));
        assert!(o.errors[1].message.contains("detail line"));
        assert_eq!(o.errors_by_file().len(), 1);
    }

    #[test]
    fn classifies_network_and_success() {
        let d = tempfile::tempdir().unwrap();
        let o = analyze(d.path(), &rr("* What went wrong:\nCould not resolve all files for configuration\n> Could not GET 'https://dl.google.com/x'. UnknownHostException", 1));
        assert_eq!(o.category, Some(Category::Network));
        let o = analyze(d.path(), &rr("BUILD SUCCESSFUL in 1m 2s", 0));
        assert!(o.success);
    }
}
