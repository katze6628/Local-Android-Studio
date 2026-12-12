//! Where everything lives. All paths follow the specification:
//!   config:   ~/.config/local-android-studio
//!   data:     ~/.local/share/local-android-studio
//!   projects: ~/AndroidProjects            (configurable)
//!   builds:   ~/AndroidProjects/Builds     (configurable)
//!   sdk:      ~/Android/Sdk                (configurable, ANDROID_HOME is respected)
use std::path::PathBuf;

pub const APP_ID: &str = "local-android-studio";

pub fn home() -> PathBuf {
    dirs::home_dir().unwrap_or_else(|| PathBuf::from("/tmp"))
}

pub fn config_dir() -> PathBuf {
    std::env::var_os("LAS_CONFIG_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| dirs::config_dir().unwrap_or_else(|| home().join(".config")).join(APP_ID))
}

pub fn data_dir() -> PathBuf {
    std::env::var_os("LAS_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| dirs::data_dir().unwrap_or_else(|| home().join(".local/share")).join(APP_ID))
}

pub fn default_projects_dir() -> PathBuf {
    home().join("AndroidProjects")
}

pub fn default_builds_dir() -> PathBuf {
    default_projects_dir().join("Builds")
}

pub fn default_sdk_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("ANDROID_HOME").or_else(|| std::env::var_os("ANDROID_SDK_ROOT")) {
        return PathBuf::from(p);
    }
    home().join("Android/Sdk")
}

/// The Gradle wrapper files (gradlew, gradle/wrapper/*) that install.sh prepared once.
/// Every generated project gets a copy, so no global Gradle is needed.
pub fn wrapper_template_dir() -> PathBuf {
    data_dir().join("gradle-wrapper-template")
}

pub fn keystore_dir() -> PathBuf {
    config_dir().join("signing")
}

pub fn db_path() -> PathBuf {
    data_dir().join("projects.sqlite")
}

pub fn logs_dir() -> PathBuf {
    data_dir().join("logs")
}
