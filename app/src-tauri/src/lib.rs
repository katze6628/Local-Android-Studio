//! Local Android Studio — describe an Android app, get a real APK, built with local AI.
//! Copyright (C) 2026 katze6628 and contributors. Licensed under the GNU GPL v3 or later.
pub mod ai;
pub mod android;
pub mod cli;
pub mod commands;
pub mod config;
pub mod db;
pub mod environment;
pub mod error;
pub mod explain;
pub mod paths;
pub mod pipeline;
pub mod runner;
pub mod security;

use commands::*;
use std::sync::{Arc, Mutex};

pub fn run() {
    let settings = config::load();
    let db = match db::Db::open_default() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("Could not open the project database: {e}");
            std::process::exit(1);
        }
    };
    let _ = std::fs::create_dir_all(&settings.projects_dir);
    let _ = std::fs::create_dir_all(&settings.builds_dir);
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState { settings: Mutex::new(settings), db: Arc::new(db), jobs: Mutex::new(Default::default()) })
        .invoke_handler(tauri::generate_handler![
            get_settings, save_settings, system_info, toolchain_status, dashboard,
            ai_detect, ai_show, ai_test, set_active_model, ai_recommend, ai_pull, ai_delete, model_stats, benchmark_start, tech_catalog, tech_check, tech_beginner, tech_profiles, tech_profile_save, tech_profile_delete, template_tech,
            design_styles, start_spec, revalidate_spec, start_generation, cancel_job,
            list_projects, get_project, delete_project, project_files, read_project_file, write_project_file,
            start_build, start_modify, project_history, history_diff, history_restore, list_builds,
            list_templates, template_spec, create_from_template,
            designer_components, designer_get, designer_apply, designer_preview,
            list_devices, install_apk, launch_test, list_avds, start_emulator, device_screenshot,
            signing_get, signing_create, signing_save, signing_remove,
            export_file, read_text, reveal,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Local Android Studio");
}
