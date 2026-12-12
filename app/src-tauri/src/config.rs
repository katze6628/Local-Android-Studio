//! Settings, stored as JSON in ~/.config/local-android-studio/settings.json (mode 0600).
use crate::error::AppResult;
use crate::paths;
use crate::security::write_private;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    // General
    pub language: String,
    pub theme: String, // dark | light | system
    pub projects_dir: PathBuf,
    pub builds_dir: PathBuf,
    // AI
    pub provider: String, // ollama | lmstudio | openai
    pub model: String,
    /// Optional separate models per stage (empty = use `model`). Same provider.
    pub model_analysis: String,
    pub model_code: String,
    pub model_fix: String,
    pub ollama_url: String,
    pub lmstudio_url: String,
    pub openai_url: String,
    pub openai_key: String,
    pub temperature: f32,
    pub context_size: u32,
    pub request_timeout_secs: u64,
    // Android
    pub sdk_dir: PathBuf,
    pub java_home: String,
    pub default_min_sdk: u32,
    pub default_target_sdk: u32,
    pub emulator_avd: String,
    // Build
    pub default_build_type: String, // debug | release | bundle
    pub auto_fix: bool,
    pub retry_limit: u32,
    pub sandbox_builds: bool,
    pub run_lint: bool,
    pub run_unit_tests: bool,
    pub offline_gradle: bool,
    // Editor
    pub editor_font: String,
    pub editor_font_size: u32,
    pub editor_theme: String,
    pub autosave: bool,
    /// Default security & privacy configuration applied to new apps (None = the studio's recommended defaults).
    pub default_tech: Option<crate::android::techconfig::TechConfig>,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            language: "en".into(),
            theme: "dark".into(),
            projects_dir: paths::default_projects_dir(),
            builds_dir: paths::default_builds_dir(),
            provider: "ollama".into(),
            model: String::new(),
            model_analysis: String::new(),
            model_code: String::new(),
            model_fix: String::new(),
            ollama_url: "http://127.0.0.1:11434".into(),
            lmstudio_url: "http://127.0.0.1:1234/v1".into(),
            openai_url: "http://127.0.0.1:8080/v1".into(),
            openai_key: String::new(),
            temperature: 0.2,
            context_size: 16384,
            request_timeout_secs: 900,
            sdk_dir: paths::default_sdk_dir(),
            java_home: String::new(),
            default_min_sdk: 24,
            default_target_sdk: 35,
            emulator_avd: String::new(),
            default_build_type: "debug".into(),
            auto_fix: true,
            retry_limit: 4,
            sandbox_builds: false,
            run_lint: false,
            run_unit_tests: false,
            offline_gradle: false,
            editor_font: "\"JetBrains Mono\", \"DejaVu Sans Mono\", monospace".into(),
            editor_font_size: 14,
            editor_theme: "vs-dark".into(),
            autosave: true,
            default_tech: None,
        }
    }
}

fn settings_path() -> PathBuf {
    paths::config_dir().join("settings.json")
}

pub fn load() -> Settings {
    std::fs::read_to_string(settings_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(s: &Settings) -> AppResult<()> {
    std::fs::create_dir_all(paths::config_dir())?;
    write_private(&settings_path(), serde_json::to_string_pretty(s)?.as_bytes())
}

/// Settings as the frontend may see them: secrets are masked.
pub fn public(s: &Settings) -> Settings {
    let mut c = s.clone();
    if !c.openai_key.is_empty() {
        c.openai_key = "••••••••".into();
    }
    c
}
