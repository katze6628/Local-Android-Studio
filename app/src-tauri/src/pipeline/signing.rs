//! Release signing.
//!
//! * Debug builds are signed automatically by the Android Gradle Plugin with the debug key (~/.android/debug.keystore).
//! * Release keystores live in ~/.config/local-android-studio/signing/ (folder 0700, files 0600). Passwords are
//!   stored there with mode 0600 — never in the project, never in logs (they are redacted), and they are passed
//!   to Gradle only through environment variables (see the generated app/build.gradle.kts).
//! * A new keystore is created with OpenJDK's keytool; passwords are handed over with `-storepass:env`
//!   so they never appear on a command line.
use crate::config::Settings;
use crate::error::{AppError, AppResult};
use crate::paths;
use crate::runner::{run, RunOpts};
use crate::security::{write_private, Program};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::time::Duration;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SigningConfig {
    pub keystore: String,
    pub alias: String,
    pub store_password: String,
    pub key_password: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct SigningPublic {
    pub configured: bool,
    pub keystore: String,
    pub alias: String,
}

fn valid_id(id: &str) -> bool { !id.is_empty() && id.len() < 64 && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') }

fn config_path(project_id: &str) -> AppResult<PathBuf> {
    if !valid_id(project_id) { return Err(AppError::Security("invalid project id".into())); }
    Ok(paths::keystore_dir().join(format!("{project_id}.json")))
}

fn ensure_dir() -> AppResult<PathBuf> {
    let d = paths::keystore_dir();
    std::fs::create_dir_all(&d)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o700))?;
    }
    Ok(d)
}

pub fn load(project_id: &str) -> Option<SigningConfig> {
    let p = config_path(project_id).ok()?;
    serde_json::from_str(&std::fs::read_to_string(p).ok()?).ok()
}

pub fn public(project_id: &str) -> SigningPublic {
    match load(project_id) {
        Some(c) => SigningPublic { configured: PathBuf::from(&c.keystore).is_file(), keystore: c.keystore, alias: c.alias },
        None => SigningPublic { configured: false, keystore: String::new(), alias: String::new() },
    }
}

pub fn save(project_id: &str, c: &SigningConfig) -> AppResult<()> {
    if !PathBuf::from(&c.keystore).is_file() { return Err(AppError::msg("The keystore file does not exist.")); }
    if c.alias.trim().is_empty() || c.store_password.len() < 6 { return Err(AppError::msg("Alias and a password of at least 6 characters are required.")); }
    ensure_dir()?;
    write_private(&config_path(project_id)?, serde_json::to_string_pretty(c)?.as_bytes())
}

pub fn remove(project_id: &str) -> AppResult<()> {
    let p = config_path(project_id)?;
    if p.exists() { std::fs::remove_file(p)?; }
    Ok(())
}

/// Environment variables for a build, plus the secret values to redact from logs.
pub type BuildEnv = (Vec<(String, String)>, Vec<String>);

/// Environment variables and secrets (for log redaction) for a build.
pub fn env_for(project_id: &str, build_type: &str) -> AppResult<BuildEnv> {
    if build_type == "debug" { return Ok((vec![], vec![])); }
    let Some(c) = load(project_id) else { return Ok((vec![], vec![])) };
    if !PathBuf::from(&c.keystore).is_file() { return Ok((vec![], vec![])); }
    Ok((vec![
        ("LAS_KEYSTORE".into(), c.keystore.clone()),
        ("LAS_KEYSTORE_PASSWORD".into(), c.store_password.clone()),
        ("LAS_KEY_ALIAS".into(), c.alias.clone()),
        ("LAS_KEY_PASSWORD".into(), if c.key_password.is_empty() { c.store_password.clone() } else { c.key_password.clone() }),
    ], vec![c.store_password.clone(), c.key_password.clone()]))
}

/// Create a new PKCS12 keystore for a project and store its configuration.
pub async fn create(project_id: &str, s: &Settings, name: &str, organization: &str, password: &str) -> AppResult<SigningPublic> {
    if password.len() < 6 { return Err(AppError::msg("The keystore password needs at least 6 characters.")); }
    let dir = ensure_dir()?;
    let ks = dir.join(format!("{project_id}.p12"));
    if ks.exists() { return Err(AppError::msg("A keystore already exists for this project.")); }
    let clean = |x: &str| x.chars().filter(|c| c.is_alphanumeric() || " .-_".contains(*c)).collect::<String>();
    let dname = format!("CN={}, O={}", clean(name).trim(), clean(organization).trim());
    let args: Vec<String> = ["-genkeypair", "-keystore", &ks.to_string_lossy(), "-storetype", "PKCS12", "-alias", "release",
        "-keyalg", "RSA", "-keysize", "4096", "-validity", "10000", "-dname", &dname, "-storepass:env", "LAS_KS_PW", "-keypass:env", "LAS_KS_PW", "-noprompt"]
        .iter().map(|x| x.to_string()).collect();
    let r = run(&Program::Keytool(args), s, RunOpts {
        timeout: Duration::from_secs(120), extra_env: vec![("LAS_KS_PW".into(), password.into())], secrets: vec![password.into()], ..Default::default()
    }).await?;
    if !r.ok() || !ks.is_file() {
        return Err(AppError::msg(format!("keytool failed: {}", r.output.trim())));
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&ks, std::fs::Permissions::from_mode(0o600))?;
    }
    save(project_id, &SigningConfig { keystore: ks.to_string_lossy().into(), alias: "release".into(), store_password: password.into(), key_password: password.into() })?;
    Ok(public(project_id))
}
