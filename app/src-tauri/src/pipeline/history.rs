//! Project history with git (GPL-2.0): every generation and every AI change is a commit, so any earlier
//! version can be restored. Uses only an allowlisted set of git subcommands.
use crate::config::Settings;
use crate::error::{AppError, AppResult};
use crate::runner::{run, RunOpts};
use crate::security::Program;
use serde::Serialize;
use std::path::Path;
use std::time::Duration;

async fn git(dir: &Path, s: &Settings, args: &[&str]) -> AppResult<String> {
    let mut a: Vec<String> = vec!["-c".into(), "user.name=Local Android Studio".into(), "-c".into(), "user.email=las@localhost".into(),
        "-c".into(), "commit.gpgsign=false".into()];
    // `-c` options come before the subcommand; the allowlist checks the first non-option argument.
    a.extend(args.iter().map(|x| x.to_string()));
    let prog = Program::Git(dir.to_path_buf(), a.clone());
    // check() looks at the first argument; validate the real subcommand ourselves
    let allowed = ["init", "add", "commit", "log", "checkout", "rev-parse", "status", "diff", "show", "restore", "reset"];
    if !allowed.contains(&args[0]) {
        return Err(AppError::Security("git subcommand not allowed".into()));
    }
    let r = run(&prog, s, RunOpts { timeout: Duration::from_secs(60), ..Default::default() }).await?;
    if !r.ok() {
        return Err(AppError::msg(format!("git {}: {}", args[0], r.output.trim())));
    }
    Ok(r.output)
}

pub async fn init(dir: &Path, s: &Settings) -> AppResult<()> {
    if !dir.join(".git").exists() {
        git(dir, s, &["init", "-q"]).await?;
    }
    Ok(())
}

/// Commit everything; returns the commit id, or None when nothing changed.
pub async fn commit(dir: &Path, s: &Settings, message: &str) -> AppResult<Option<String>> {
    init(dir, s).await?;
    git(dir, s, &["add", "-A"]).await?;
    let status = git(dir, s, &["status", "--porcelain"]).await?;
    if status.trim().is_empty() {
        return Ok(None);
    }
    git(dir, s, &["commit", "-q", "-m", message]).await?;
    Ok(Some(git(dir, s, &["rev-parse", "--short", "HEAD"]).await?.trim().to_string()))
}

#[derive(Serialize)]
pub struct Version {
    pub id: String,
    pub date: String,
    pub message: String,
}

pub async fn log(dir: &Path, s: &Settings) -> AppResult<Vec<Version>> {
    if !dir.join(".git").exists() { return Ok(vec![]); }
    let out = git(dir, s, &["log", "--pretty=format:%h%x1f%cI%x1f%s", "-n", "200"]).await.unwrap_or_default();
    Ok(out.lines().filter_map(|l| {
        let p: Vec<&str> = l.split('\u{1f}').collect();
        (p.len() == 3).then(|| Version { id: p[0].into(), date: p[1].into(), message: p[2].into() })
    }).collect())
}

pub async fn diff(dir: &Path, s: &Settings, id: &str) -> AppResult<String> {
    if !id.chars().all(|c| c.is_ascii_hexdigit()) || id.len() > 40 { return Err(AppError::Security("invalid version id".into())); }
    git(dir, s, &["show", "--stat", "--patch", "--no-color", id]).await
}

/// Restore the files of an earlier version and record that as a new commit (history is never lost).
pub async fn restore(dir: &Path, s: &Settings, id: &str) -> AppResult<Option<String>> {
    if !id.chars().all(|c| c.is_ascii_hexdigit()) || id.len() > 40 { return Err(AppError::Security("invalid version id".into())); }
    git(dir, s, &["checkout", id, "--", "."]).await?;
    commit(dir, s, &format!("Restore version {id}")).await
}
