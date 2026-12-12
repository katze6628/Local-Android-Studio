//! Final delivery: copy the verified APK to ~/AndroidProjects/Builds/<App>/ together with build-info.json,
//! build.log and (optionally) a ZIP of the source project.
use crate::android::spec::AppSpec;
use crate::error::AppResult;
use crate::pipeline::apk::Validation;
use crate::security::{safe_name, safe_write};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
pub struct Delivery {
    pub app_name: String,
    pub package: String,
    pub apk_path: String,
    pub apk_file: String,
    pub apk_size: u64,
    pub build_type: String,
    pub build_status: String,
    pub validation_status: String,
    pub output_dir: String,
    pub build_info: String,
    pub build_log: String,
    pub source_zip: Option<String>,
    pub min_sdk: u32,
    pub target_sdk: u32,
    pub build_date: String,
    pub duration_ms: u128,
    pub install_instructions: Vec<String>,
    /// SHA-256 of the delivered APK, so the user can verify the exact file.
    pub apk_sha256: String,
}

/// SHA-256 of a file as lowercase hex.
pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    let mut f = std::fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 65536];
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 { break; }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

#[allow(clippy::too_many_arguments)]
pub fn deliver(builds_dir: &Path, project: &Path, spec: &AppSpec, built: &Path, build_type: &str, validation: &Validation,
               log: &str, duration_ms: u128, attempts: u32, with_source: bool, notes: &[String]) -> AppResult<Delivery> {
    let name = safe_name(&spec.name);
    let out = builds_dir.join(&name);
    std::fs::create_dir_all(&out)?;
    let ext = built.extension().map(|e| e.to_string_lossy().to_string()).unwrap_or_else(|| "apk".into());
    let suffix = match build_type { "release" => "release", "bundle" => "release", _ => "debug" };
    let file = format!("{name}-{suffix}.{ext}");
    let dst = out.join(&file);
    // copy via temp + rename so a half-copied APK is never offered
    let tmp = out.join(format!(".{file}.part"));
    std::fs::copy(built, &tmp)?;
    std::fs::rename(&tmp, &dst)?;
    let size = std::fs::metadata(&dst)?.len();
    let apk_sha256 = sha256_file(&dst).unwrap_or_default();
    safe_write(&out.join("build.log"), log.as_bytes())?;
    // SBOM: every component in the app, with the APK hash, so the build is verifiable.
    safe_write(&out.join("SBOM.md"), crate::android::sbom::markdown(spec, &apk_sha256).as_bytes())?;
    let now = chrono::Local::now();
    let info = serde_json::json!({
        "app_name": spec.name, "package": spec.package, "file": file, "size_bytes": size, "build_type": build_type,
        "debug_signed": validation.info.debug_signed, "min_sdk": spec.min_sdk, "target_sdk": spec.target_sdk,
        "build_date": now.to_rfc3339(), "duration_ms": duration_ms, "fix_attempts": attempts, "validation": validation,
        "notes": notes, "generator": format!("Local Android Studio {}", env!("CARGO_PKG_VERSION")),
        "apk_sha256": apk_sha256,
    });
    safe_write(&out.join("build-info.json"), serde_json::to_string_pretty(&info)?.as_bytes())?;
    let source_zip = if with_source { Some(zip_project(project, &out.join("source-project.zip"))?.to_string_lossy().to_string()) } else { None };
    let mut install = vec![
        "Copy the APK to your phone (USB, cloud drive or e-mail), open it and allow 'Install unknown apps' for the app you open it with.".to_string(),
        format!("Or with a USB cable and USB debugging on: adb install -r \"{}\"", dst.display()),
        "Or press 'Install on connected device' in Local Android Studio.".into(),
    ];
    if validation.info.debug_signed {
        install.push("This is a debug build signed with a debug key: fine for testing, not for publishing on Google Play.".into());
    }
    if ext == "aab" {
        install = vec!["An Android App Bundle (.aab) is for uploading to an app store; it cannot be installed directly. Build an APK to install it on a phone.".into()];
    }
    Ok(Delivery {
        app_name: spec.name.clone(),
        package: spec.package.clone(),
        apk_path: dst.to_string_lossy().to_string(),
        apk_file: file,
        apk_size: size,
        build_type: build_type.into(),
        build_status: "BUILD SUCCESSFUL".into(),
        validation_status: if validation.valid { "VERIFIED".into() } else { "NOT VERIFIED".into() },
        output_dir: out.to_string_lossy().to_string(),
        build_info: out.join("build-info.json").to_string_lossy().to_string(),
        build_log: out.join("build.log").to_string_lossy().to_string(),
        source_zip,
        min_sdk: spec.min_sdk,
        target_sdk: spec.target_sdk,
        build_date: now.to_rfc3339(),
        duration_ms,
        install_instructions: install,
        apk_sha256,
    })
}

/// ZIP the source project without build outputs, caches, local paths and git data.
pub fn zip_project(project: &Path, dst: &Path) -> AppResult<PathBuf> {
    let tmp = dst.with_extension("zip.part");
    let f = std::fs::File::create(&tmp)?;
    let mut z = zip::ZipWriter::new(f);
    let opts = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let exec = opts.unix_permissions(0o755);
    let skip = |rel: &str| {
        rel.starts_with(".git") || rel.starts_with(".gradle") || rel.starts_with("build/") || rel.starts_with("app/build/")
            || rel == "local.properties" || rel.starts_with(".idea") || rel.contains("/.las-") || rel.ends_with(".tmp")
    };
    for e in walkdir::WalkDir::new(project).into_iter().filter_map(|e| e.ok()) {
        if !e.file_type().is_file() { continue; }
        let rel = e.path().strip_prefix(project).unwrap().to_string_lossy().replace('\\', "/");
        if skip(&rel) { continue; }
        z.start_file(&rel, if rel == "gradlew" { exec } else { opts })?;
        z.write_all(&std::fs::read(e.path())?)?;
    }
    z.finish()?;
    std::fs::rename(&tmp, dst)?;
    Ok(dst.to_path_buf())
}
