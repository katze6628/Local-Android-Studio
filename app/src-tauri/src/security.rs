//! Treat AI output as untrusted.
//!
//! * Every path the AI (or the frontend) names is resolved inside a base folder; `..`, absolute paths
//!   and symlinks that leave the folder are refused (`inside`, ported from OpenKatzeAI).
//! * Files are written atomically (temp file + rename), secrets with mode 0600.
//! * Only a fixed allowlist of programs can be started (`Program`), never a shell, never as root.
//! * Gradle builds can optionally run in a bubblewrap sandbox (ported from OpenKatzeAI): only the project
//!   folder, ~/.gradle and the build output are writable, the rest of your home folder is hidden.
//! * Passwords are redacted from every log line (`redact`).
use crate::error::{AppError, AppResult};
use std::io::Write;
use std::path::{Component, Path, PathBuf};

/// Resolve `rel` inside `base`. Refuses absolute paths, `..`, and anything that resolves outside `base`.
pub fn inside(base: &Path, rel: &str) -> AppResult<PathBuf> {
    let rel = rel.trim().trim_start_matches("./");
    if rel.is_empty() {
        return Err(AppError::Security("empty path".into()));
    }
    let p = Path::new(rel);
    if p.is_absolute() {
        return Err(AppError::Security(format!("absolute paths are not allowed: {rel}")));
    }
    for c in p.components() {
        match c {
            Component::Normal(s) => {
                let s = s.to_string_lossy();
                if s.contains('\0') {
                    return Err(AppError::Security("invalid character in path".into()));
                }
            }
            Component::CurDir => {}
            _ => return Err(AppError::Security(format!("path leaves the project folder: {rel}"))),
        }
    }
    let base_real = base.canonicalize().map_err(|e| AppError::msg(format!("{}: {e}", base.display())))?;
    let target = base_real.join(p);
    // Check every existing ancestor after resolving symlinks.
    let mut probe = target.clone();
    loop {
        if probe.exists() {
            let real = probe.canonicalize()?;
            if !real.starts_with(&base_real) {
                return Err(AppError::Security(format!("path leaves the project folder through a link: {rel}")));
            }
            break;
        }
        if !probe.pop() {
            break;
        }
    }
    Ok(target)
}

/// Only these file types may be written by the AI into a project.
pub fn allowed_project_file(rel: &str) -> bool {
    let lower = rel.to_ascii_lowercase();
    let ok_ext = [".kt", ".kts", ".xml", ".json", ".properties", ".pro", ".md", ".txt", ".toml"];
    if lower.ends_with("gradlew") || lower.ends_with(".jar") || lower.ends_with(".sh") || lower.ends_with(".bat") {
        return false;
    }
    if lower.starts_with("gradle/wrapper/") || lower == "local.properties" {
        return false;
    }
    ok_ext.iter().any(|e| lower.ends_with(e))
}

fn atomic_write(target: &Path, content: &[u8], mode: Option<u32>) -> AppResult<()> {
    let dir = target.parent().ok_or_else(|| AppError::msg("no parent folder"))?;
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(".las-{}.tmp", uuid::Uuid::new_v4().simple()));
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(content)?;
        f.sync_all().ok();
    }
    #[cfg(unix)]
    if let Some(m) = mode {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(m))?;
    }
    std::fs::rename(&tmp, target).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        AppError::Io(e)
    })
}

pub fn safe_write(target: &Path, content: &[u8]) -> AppResult<()> {
    atomic_write(target, content, None)
}

pub fn write_private(target: &Path, content: &[u8]) -> AppResult<()> {
    atomic_write(target, content, Some(0o600))
}

/// Remove secrets from text that goes into logs or to the AI.
pub fn redact(text: &str, secrets: &[String]) -> String {
    let mut out = text.to_string();
    for s in secrets.iter().filter(|s| s.len() >= 3) {
        out = out.replace(s.as_str(), "******");
    }
    out
}

/// Validate an Android application id such as `com.example.todo`.
pub fn valid_package(pkg: &str) -> bool {
    let re = regex::Regex::new(r"^[a-z][a-z0-9_]*(\.[a-z][a-z0-9_]*)+$").unwrap();
    const KEYWORDS: &[&str] = &[
        "package", "class", "fun", "val", "var", "object", "interface", "import", "return", "true", "false", "null",
        "this", "super", "is", "in", "as", "when", "if", "else", "for", "while", "do", "try", "catch", "throw",
        "typealias", "typeof", "break", "continue", "int", "new", "default", "public", "private", "static",
    ];
    re.is_match(pkg) && pkg.len() <= 120 && pkg.split('.').all(|p| !KEYWORDS.contains(&p))
}

/// Turn any app name into a safe identifier for folders and Kotlin (e.g. "My Fitness!" -> "MyFitness").
pub fn safe_name(name: &str) -> String {
    let mut out = String::new();
    let mut upper = true;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            if upper {
                out.push(ch.to_ascii_uppercase());
                upper = false;
            } else {
                out.push(ch);
            }
        } else {
            upper = true;
        }
    }
    if out.is_empty() || out.chars().next().unwrap().is_ascii_digit() {
        out.insert_str(0, "App");
    }
    out.truncate(48);
    out
}

/// The only programs this application starts. Nothing generated by the AI is ever run as a shell command.
#[derive(Debug, Clone)]
pub enum Program {
    /// `<project>/gradlew <allowed tasks>`
    Gradle { project: PathBuf, tasks: Vec<String> },
    Java(Vec<String>),
    Keytool(Vec<String>),
    Aapt2(PathBuf, Vec<String>),
    Apksigner(PathBuf, Vec<String>),
    Adb(PathBuf, Vec<String>),
    Emulator(PathBuf, Vec<String>),
    Git(PathBuf, Vec<String>),
}

pub const ALLOWED_GRADLE_TASKS: &[&str] = &[
    "assembleDebug", "assembleRelease", "bundleRelease", "bundleDebug", "lintDebug", "testDebugUnitTest",
    "connectedDebugAndroidTest", "clean", "--offline", "--console=plain", "--stacktrace", "--no-daemon", "--warning-mode=summary",
    "--build-cache", "-q",
];

impl Program {
    pub fn check(&self) -> AppResult<()> {
        if let Program::Gradle { tasks, .. } = self {
            for t in tasks {
                if !ALLOWED_GRADLE_TASKS.contains(&t.as_str()) {
                    return Err(AppError::Security(format!("Gradle task not allowed: {t}")));
                }
            }
        }
        if let Program::Git(_, args) = self {
            let allowed = ["init", "add", "commit", "log", "checkout", "rev-parse", "status", "diff", "show", "config", "restore", "reset"];
            // skip `-c key=value` configuration pairs to find the subcommand
            let mut i = 0;
            while i < args.len() && args[i] == "-c" { i += 2; }
            if args.get(i).map(|a| !allowed.contains(&a.as_str())).unwrap_or(true) {
                return Err(AppError::Security("git subcommand not allowed".into()));
            }
        }
        #[cfg(unix)]
        if unsafe_is_root() {
            return Err(AppError::Security("Local Android Studio never runs builds as root. Start it as your normal user.".into()));
        }
        Ok(())
    }
}

#[cfg(unix)]
fn unsafe_is_root() -> bool {
    // getuid via /proc avoids a libc dependency.
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("Uid:")).map(|l| l.split_whitespace().nth(1) == Some("0")))
        .unwrap_or(false)
        && std::env::var_os("LAS_ALLOW_ROOT_FOR_TESTS").is_none()
}

/// Bubblewrap argv that runs `argv` with only `writable` folders writable and the rest of $HOME hidden.
/// Network stays available because Gradle downloads dependencies.
pub fn sandbox_argv(argv: &[String], writable: &[PathBuf], readable: &[PathBuf]) -> Option<Vec<String>> {
    let bwrap = which("bwrap")?;
    let home = crate::paths::home();
    let mut a: Vec<String> = vec![
        bwrap.to_string_lossy().into(), "--ro-bind".into(), "/".into(), "/".into(), "--dev".into(), "/dev".into(),
        "--proc".into(), "/proc".into(), "--tmpfs".into(), "/tmp".into(),
    ];
    for d in ["/home", "/root", "/media", "/mnt", "/srv"] {
        if Path::new(d).is_dir() {
            a.extend(["--tmpfs".into(), d.into()]);
        }
    }
    if !home.starts_with("/home") && !home.starts_with("/root") {
        a.extend(["--tmpfs".into(), home.to_string_lossy().into()]);
    }
    for r in readable {
        if r.exists() {
            let s = r.to_string_lossy().to_string();
            a.extend(["--ro-bind".into(), s.clone(), s]);
        }
    }
    for w in writable {
        let _ = std::fs::create_dir_all(w);
        let s = w.to_string_lossy().to_string();
        a.extend(["--bind".into(), s.clone(), s]);
    }
    a.extend(["--unshare-all".into(), "--share-net".into(), "--die-with-parent".into(), "--new-session".into()]);
    a.extend(argv.iter().cloned());
    Some(a)
}

pub fn which(cmd: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path).map(|d| d.join(cmd)).find(|p| p.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inside_refuses_escapes() {
        let d = tempfile::tempdir().unwrap();
        assert!(inside(d.path(), "app/src/Main.kt").is_ok());
        assert!(inside(d.path(), "../x").is_err());
        assert!(inside(d.path(), "/etc/passwd").is_err());
        assert!(inside(d.path(), "a/../../b").is_err());
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/etc", d.path().join("link")).unwrap();
            assert!(inside(d.path(), "link/passwd").is_err());
        }
    }

    #[test]
    fn package_and_names() {
        assert!(valid_package("com.example.todo"));
        assert!(!valid_package("com.example.class"));
        assert!(!valid_package("Com.Example"));
        assert!(!valid_package("todo"));
        assert_eq!(safe_name("my fitness tracker!"), "MyFitnessTracker");
        assert_eq!(safe_name("123"), "App123");
    }

    #[test]
    fn gradle_allowlist() {
        let ok = Program::Gradle { project: "/tmp".into(), tasks: vec!["assembleDebug".into()] };
        let bad = Program::Gradle { project: "/tmp".into(), tasks: vec!["-Dorg.gradle.jvmargs=x".into()] };
        std::env::set_var("LAS_ALLOW_ROOT_FOR_TESTS", "1");
        assert!(ok.check().is_ok());
        assert!(bad.check().is_err());
    }

    #[test]
    fn redaction() {
        assert_eq!(redact("pw=hunter2 ok", &["hunter2".into()]), "pw=****** ok");
    }

    #[test]
    fn file_types() {
        assert!(allowed_project_file("app/src/main/java/a/B.kt"));
        assert!(!allowed_project_file("gradlew"));
        assert!(!allowed_project_file("gradle/wrapper/gradle-wrapper.properties"));
        assert!(!allowed_project_file("evil.sh"));
    }
}
