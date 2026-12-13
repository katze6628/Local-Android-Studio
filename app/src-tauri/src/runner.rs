//! Starts allowlisted programs (see security::Program), streams their output line by line,
//! enforces a time limit and can be cancelled. Never uses a shell.
use crate::config::Settings;
use crate::error::{AppError, AppResult};
use crate::security::{redact, sandbox_argv, which, Program};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;

pub struct RunResult {
    pub code: Option<i32>,
    pub output: String,
    pub timed_out: bool,
    pub cancelled: bool,
}

impl RunResult {
    pub fn ok(&self) -> bool {
        self.code == Some(0) && !self.timed_out && !self.cancelled
    }
}

pub fn sdk_tool(sdk: &Path, rel_glob_dir: &str, name: &str) -> Option<PathBuf> {
    // build-tools/<version>/aapt2 : pick the highest version present.
    if rel_glob_dir == "build-tools" {
        let mut versions: Vec<PathBuf> = std::fs::read_dir(sdk.join("build-tools")).ok()?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.join(name).is_file())
            .collect();
        versions.sort_by_key(|b| std::cmp::Reverse(version_key(b)));
        return versions.first().map(|p| p.join(name));
    }
    let p = sdk.join(rel_glob_dir).join(name);
    if p.is_file() { Some(p) } else { which(name) }
}

fn version_key(p: &Path) -> Vec<u32> {
    p.file_name().map(|n| n.to_string_lossy().split(|c: char| !c.is_ascii_digit()).filter_map(|x| x.parse().ok()).collect()).unwrap_or_default()
}

pub fn java_home(settings: &Settings) -> Option<PathBuf> {
    if !settings.java_home.is_empty() {
        return Some(PathBuf::from(&settings.java_home));
    }
    if let Some(j) = std::env::var_os("JAVA_HOME") {
        return Some(PathBuf::from(j));
    }
    // /usr/lib/jvm/java-21-openjdk-amd64 etc.: prefer 17, then 21, then anything.
    let mut cands: Vec<PathBuf> = std::fs::read_dir("/usr/lib/jvm").ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.join("bin/javac").is_file())
        .collect();
    cands.sort_by_key(|p| {
        let n = p.to_string_lossy().to_string();
        if n.contains("-17-") { 0 } else if n.contains("-21-") { 1 } else { 2 }
    });
    cands.into_iter().next()
}

/// A resolved command: argv, working directory and environment variables.
type ResolvedCommand = (Vec<String>, PathBuf, Vec<(String, String)>);

/// Builds the actual argv + cwd + env for a program.
fn resolve(p: &Program, s: &Settings) -> AppResult<ResolvedCommand> {
    let sdk = s.sdk_dir.clone();
    let mut env: Vec<(String, String)> = vec![
        ("ANDROID_HOME".into(), sdk.to_string_lossy().into()),
        ("ANDROID_SDK_ROOT".into(), sdk.to_string_lossy().into()),
    ];
    if let Some(j) = java_home(s) {
        env.push(("JAVA_HOME".into(), j.to_string_lossy().into()));
    }
    let need = |o: Option<PathBuf>, what: &str| o.ok_or_else(|| AppError::msg(format!("{what} was not found. Run setup-check.sh or set the Android SDK location in Settings.")));
    Ok(match p {
        Program::Gradle { project, tasks } => {
            let gw = project.join("gradlew");
            if !gw.is_file() {
                return Err(AppError::msg("This project has no Gradle wrapper (gradlew). Re-run install.sh to prepare the wrapper template."));
            }
            let mut a = vec![gw.to_string_lossy().to_string()];
            a.extend(tasks.iter().cloned());
            (a, project.clone(), env)
        }
        Program::Java(args) => {
            let j = java_home(s).map(|h| h.join("bin/java")).filter(|p| p.is_file()).or_else(|| which("java"));
            let mut a = vec![need(j, "Java")?.to_string_lossy().to_string()];
            a.extend(args.iter().cloned());
            (a, std::env::temp_dir(), env)
        }
        Program::Keytool(args) => {
            let j = java_home(s).map(|h| h.join("bin/keytool")).filter(|p| p.is_file()).or_else(|| which("keytool"));
            let mut a = vec![need(j, "keytool (OpenJDK)")?.to_string_lossy().to_string()];
            a.extend(args.iter().cloned());
            (a, std::env::temp_dir(), env)
        }
        Program::Aapt2(cwd, args) => {
            let mut a = vec![need(sdk_tool(&sdk, "build-tools", "aapt2"), "aapt2 (Android build-tools)")?.to_string_lossy().to_string()];
            a.extend(args.iter().cloned());
            (a, cwd.clone(), env)
        }
        Program::Apksigner(cwd, args) => {
            let mut a = vec![need(sdk_tool(&sdk, "build-tools", "apksigner"), "apksigner (Android build-tools)")?.to_string_lossy().to_string()];
            a.extend(args.iter().cloned());
            (a, cwd.clone(), env)
        }
        Program::Adb(cwd, args) => {
            let mut a = vec![need(sdk_tool(&sdk, "platform-tools", "adb"), "adb (Android platform-tools)")?.to_string_lossy().to_string()];
            a.extend(args.iter().cloned());
            (a, cwd.clone(), env)
        }
        Program::Emulator(cwd, args) => {
            let mut a = vec![need(sdk_tool(&sdk, "emulator", "emulator"), "Android emulator")?.to_string_lossy().to_string()];
            a.extend(args.iter().cloned());
            (a, cwd.clone(), env)
        }
        Program::Git(cwd, args) => {
            let mut a = vec![need(which("git"), "git")?.to_string_lossy().to_string()];
            a.extend(args.iter().cloned());
            env.push(("GIT_TERMINAL_PROMPT".into(), "0".into()));
            (a, cwd.clone(), env)
        }
    })
}

pub struct RunOpts<'a> {
    pub timeout: Duration,
    pub cancel: Option<Arc<AtomicBool>>,
    pub on_line: Option<&'a (dyn Fn(&str) + Send + Sync)>,
    pub extra_env: Vec<(String, String)>,
    pub secrets: Vec<String>,
    pub sandbox: bool,
}

impl Default for RunOpts<'_> {
    fn default() -> Self {
        RunOpts { timeout: Duration::from_secs(120), cancel: None, on_line: None, extra_env: vec![], secrets: vec![], sandbox: false }
    }
}

pub async fn run(p: &Program, s: &Settings, opts: RunOpts<'_>) -> AppResult<RunResult> {
    p.check()?;
    let (mut argv, cwd, mut env) = resolve(p, s)?;
    env.extend(opts.extra_env.iter().cloned());
    if opts.sandbox {
        if let Program::Gradle { project, .. } = p {
            let home = crate::paths::home();
            let writable = vec![project.clone(), home.join(".gradle"), home.join(".android"), s.builds_dir.clone()];
            let mut readable = vec![s.sdk_dir.clone(), crate::paths::wrapper_template_dir()];
            if let Some(j) = java_home(s) { readable.push(j); }
            match sandbox_argv(&argv, &writable, &readable) {
                Some(a) => {
                    argv = a;
                    env.push(("HOME".into(), home.to_string_lossy().into()));
                }
                None => return Err(AppError::msg("Sandboxed builds are switched on, but bubblewrap (bwrap) is not installed: sudo apt install bubblewrap")),
            }
        }
    }
    let mut cmd = Command::new(&argv[0]);
    cmd.args(&argv[1..]).current_dir(&cwd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).kill_on_drop(true);
    for (k, v) in &env {
        cmd.env(k, v);
    }
    #[cfg(unix)]
    {
        cmd.process_group(0);
    }
    let mut child = cmd.spawn().map_err(|e| AppError::msg(format!("Could not start {}: {e}", argv[0])))?;
    let out = child.stdout.take().unwrap();
    let err = child.stderr.take().unwrap();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let tx2 = tx.clone();
    tokio::spawn(async move {
        let mut l = BufReader::new(out).lines();
        while let Ok(Some(line)) = l.next_line().await { let _ = tx.send(line); }
    });
    tokio::spawn(async move {
        let mut l = BufReader::new(err).lines();
        while let Ok(Some(line)) = l.next_line().await { let _ = tx2.send(line); }
    });
    let mut output = String::new();
    let deadline = tokio::time::Instant::now() + opts.timeout;
    let (mut timed_out, mut cancelled) = (false, false);
    let mut code = None;
    loop {
        tokio::select! {
            line = rx.recv() => {
                match line {
                    Some(line) => {
                        let line = redact(&line, &opts.secrets);
                        if let Some(cb) = opts.on_line { cb(&line); }
                        if output.len() < 8_000_000 { output.push_str(&line); output.push('\n'); }
                    }
                    None => {
                        let st = child.wait().await?;
                        code = st.code();
                        break;
                    }
                }
            }
            _ = tokio::time::sleep_until(deadline) => { timed_out = true; break; }
            _ = tokio::time::sleep(Duration::from_millis(300)) => {
                if opts.cancel.as_ref().map(|c| c.load(Ordering::Relaxed)).unwrap_or(false) { cancelled = true; break; }
            }
        }
    }
    if timed_out || cancelled {
        #[cfg(unix)]
        if let Some(pid) = child.id() {
            // Kill the whole process group (Gradle starts workers).
            let _ = std::process::Command::new("kill").args(["-KILL", &format!("-{pid}")]).status();
        }
        let _ = child.kill().await;
    }
    Ok(RunResult { code, output, timed_out, cancelled })
}
