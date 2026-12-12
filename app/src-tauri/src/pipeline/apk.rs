//! APK (and AAB) validation. Every check reports passed / failed / skipped with details; nothing is
//! reported as passed unless it actually ran and passed.
use crate::config::Settings;
use crate::runner::{run, RunOpts};
use crate::security::Program;
use serde::Serialize;
use std::io::Read;
use std::path::Path;
use std::time::Duration;

#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub name: String,
    /// passed | failed | skipped
    pub status: String,
    pub detail: String,
}

fn ck(name: &str, status: &str, detail: impl Into<String>) -> Check {
    Check { name: name.into(), status: status.into(), detail: detail.into() }
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct ApkInfo {
    pub package: String,
    pub version_code: String,
    pub version_name: String,
    pub min_sdk: String,
    pub target_sdk: String,
    pub label: String,
    pub launchable_activity: String,
    pub signer: String,
    pub debug_signed: bool,
    pub size: u64,
    /// Permissions the APK requests (from aapt2).
    pub permissions: Vec<String>,
    /// android:allowBackup from the compiled manifest (None = not read).
    pub allow_backup: Option<bool>,
    /// The compiled manifest has data extraction rules (Android 12+ backup/transfer rules).
    pub extraction_rules: bool,
    /// Tracker / proprietary SDK signatures found in the app code (None = code not scanned).
    pub trackers: Option<Vec<String>>,
}

/// Code signatures of trackers, analytics, ads and proprietary Google services, as type descriptors in DEX
/// files (in the style of the Exodus Privacy signatures).
pub const TRACKER_SIGNATURES: &[(&str, &str)] = &[
    ("Lcom/google/android/gms/", "Google Play Services"),
    ("Lcom/google/firebase/", "Firebase"),
    ("Lcom/google/android/play/core/", "Google Play Core"),
    ("Lcom/google/android/datatransport/", "Google data transport"),
    ("Lcom/crashlytics/", "Crashlytics"),
    ("Lcom/facebook/", "Facebook SDK"),
    ("Lcom/appsflyer/", "AppsFlyer"),
    ("Lcom/adjust/sdk/", "Adjust"),
    ("Lcom/mixpanel/", "Mixpanel"),
    ("Lcom/amplitude/", "Amplitude"),
    ("Lcom/segment/analytics/", "Segment"),
    ("Lcom/flurry/", "Flurry"),
    ("Lcom/onesignal/", "OneSignal"),
    ("Lio/sentry/", "Sentry"),
    ("Lcom/bugsnag/", "Bugsnag"),
    ("Lcom/microsoft/appcenter/", "App Center"),
    ("Lcom/unity3d/ads/", "Unity Ads"),
    ("Lcom/applovin/", "AppLovin"),
    ("Lcom/ironsource/", "ironSource"),
    ("Lcom/huawei/hms/", "Huawei Mobile Services"),
];

/// Scans every classes*.dex in the APK for tracker signatures. None when the APK could not be read.
pub fn scan_trackers(path: &Path) -> Option<Vec<String>> {
    let f = std::fs::File::open(path).ok()?;
    let mut zip = zip::ZipArchive::new(f).ok()?;
    let mut found: Vec<String> = vec![];
    let mut scanned = 0;
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).ok()?;
        let name = e.name().to_string();
        if !(name.starts_with("classes") && name.ends_with(".dex")) { continue; }
        let mut buf = Vec::new();
        if e.read_to_end(&mut buf).is_err() { return None; }
        scanned += 1;
        for (sig, label) in TRACKER_SIGNATURES {
            if !found.iter().any(|x| x == label) && buf.windows(sig.len()).any(|w| w == sig.as_bytes()) { found.push(label.to_string()); }
        }
    }
    if scanned == 0 { None } else { Some(found) }
}

#[derive(Debug, Clone, Serialize)]
pub struct Validation {
    pub valid: bool,
    pub checks: Vec<Check>,
    pub info: ApkInfo,
}

/// Structural checks that need no Android tools: exists, non-empty, ZIP, required entries, binary manifest.
pub fn structural(path: &Path) -> (Vec<Check>, bool) {
    let mut checks = vec![];
    let is_aab = path.extension().map(|e| e == "aab").unwrap_or(false);
    let meta = match std::fs::metadata(path) {
        Ok(m) if m.is_file() => m,
        _ => {
            checks.push(ck("File exists", "failed", path.display().to_string()));
            return (checks, false);
        }
    };
    checks.push(ck("File exists", "passed", path.display().to_string()));
    if meta.len() == 0 {
        checks.push(ck("File is not empty", "failed", "0 bytes"));
        return (checks, false);
    }
    checks.push(ck("File is not empty", "passed", format!("{} bytes", meta.len())));
    let file = match std::fs::File::open(path) { Ok(f) => f, Err(e) => { checks.push(ck("Valid ZIP archive", "failed", e.to_string())); return (checks, false); } };
    let mut zip = match zip::ZipArchive::new(file) {
        Ok(z) => z,
        Err(e) => { checks.push(ck("Valid ZIP archive", "failed", e.to_string())); return (checks, false); }
    };
    checks.push(ck("Valid ZIP archive", "passed", format!("{} entries", zip.len())));
    let (manifest, dex) = if is_aab { ("base/manifest/AndroidManifest.xml", "base/dex/classes.dex") } else { ("AndroidManifest.xml", "classes.dex") };
    let mut ok = true;
    for (label, entry) in [("Contains AndroidManifest.xml", manifest), ("Contains compiled code (classes.dex)", dex)] {
        if zip.by_name(entry).is_ok() { checks.push(ck(label, "passed", entry)); } else { checks.push(ck(label, "failed", format!("{entry} missing"))); ok = false; }
    }
    if !is_aab {
        if zip.by_name("resources.arsc").is_ok() { checks.push(ck("Contains resources (resources.arsc)", "passed", "")); }
        else { checks.push(ck("Contains resources (resources.arsc)", "failed", "missing")); ok = false; }
        // Binary XML manifest starts with chunk type 0x0003, header size 0x0008.
        if let Ok(mut m) = zip.by_name("AndroidManifest.xml") {
            let mut head = [0u8; 4];
            if m.read_exact(&mut head).is_ok() && head == [0x03, 0x00, 0x08, 0x00] {
                checks.push(ck("Manifest is compiled binary XML", "passed", ""));
            } else {
                checks.push(ck("Manifest is compiled binary XML", "failed", "unexpected header"));
                ok = false;
            }
        }
        let signed_v1 = (0..zip.len()).any(|i| zip.by_index(i).map(|f| f.name().starts_with("META-INF/") && (f.name().ends_with(".RSA") || f.name().ends_with(".EC") || f.name().ends_with(".DSA"))).unwrap_or(false));
        checks.push(ck("JAR (v1) signature files", if signed_v1 { "passed" } else { "skipped" },
            if signed_v1 { "present" } else { "not present (normal with minSdk ≥ 24: v2/v3 signatures are used; checked by apksigner below)" }));
    }
    (checks, ok)
}

fn badging_value(text: &str, key: &str) -> String {
    let re = regex::Regex::new(&format!(r"{}='([^']*)'", regex::escape(key))).unwrap();
    re.captures(text).map(|c| c[1].to_string()).unwrap_or_default()
}

pub async fn validate(path: &Path, expected_package: &str, s: &Settings) -> Validation {
    let (mut checks, mut valid) = structural(path);
    let mut info = ApkInfo { size: std::fs::metadata(path).map(|m| m.len()).unwrap_or(0), ..Default::default() };
    let is_aab = path.extension().map(|e| e == "aab").unwrap_or(false);
    if !valid || is_aab {
        if is_aab && valid {
            checks.push(ck("Inspected with aapt2", "skipped", "App bundles are inspected by bundletool / Google Play, not aapt2"));
            checks.push(ck("Signature", "skipped", "App bundles are signed by the upload key and verified by Google Play"));
        }
        return Validation { valid, checks, info };
    }
    let dir = path.parent().unwrap_or(Path::new("/")).to_path_buf();
    let p = path.to_string_lossy().to_string();
    // aapt2 dump badging
    match run(&Program::Aapt2(dir.clone(), vec!["dump".into(), "badging".into(), p.clone()]), s, RunOpts { timeout: Duration::from_secs(60), ..Default::default() }).await {
        Ok(r) if r.ok() => {
            let out = r.output;
            let pkg_line = out.lines().find(|l| l.starts_with("package:")).unwrap_or("");
            info.package = badging_value(pkg_line, "name");
            info.version_code = badging_value(pkg_line, "versionCode");
            info.version_name = badging_value(pkg_line, "versionName");
            // aapt2 writes "minSdkVersion:'24'", older tools "sdkVersion:'24'"
            info.min_sdk = out.lines().find_map(|l| l.strip_prefix("minSdkVersion:").or_else(|| l.strip_prefix("sdkVersion:")))
                .map(|v| v.trim_matches(|c| c == '\'' || c == ' ').to_string()).unwrap_or_default();
            info.target_sdk = out.lines().find(|l| l.starts_with("targetSdkVersion:")).map(|l| l.trim_start_matches("targetSdkVersion:").trim_matches(|c| c == '\'' || c == ' ').to_string()).unwrap_or_default();
            info.label = out.lines().find(|l| l.starts_with("application-label:")).map(|l| l.trim_start_matches("application-label:").trim_matches('\'').to_string()).unwrap_or_default();
            info.launchable_activity = out.lines().find(|l| l.starts_with("launchable-activity:")).map(|l| badging_value(l, "name")).unwrap_or_default();
            info.permissions = out.lines().filter(|l| l.starts_with("uses-permission:")).map(|l| badging_value(l, "name")).filter(|p| !p.is_empty()).collect();
            checks.push(ck("Inspected with aapt2 (valid Android package)", "passed", format!("{} {} (versionCode {})", info.package, info.version_name, info.version_code)));
            if info.package == expected_package {
                checks.push(ck("Package name is correct", "passed", info.package.clone()));
            } else {
                checks.push(ck("Package name is correct", "failed", format!("expected {expected_package}, found {}", info.package)));
                valid = false;
            }
            if info.launchable_activity.is_empty() {
                checks.push(ck("Manifest declares a launcher activity", "failed", "no launchable-activity"));
                valid = false;
            } else {
                checks.push(ck("Manifest declares a launcher activity", "passed", info.launchable_activity.clone()));
            }
        }
        Ok(r) => {
            checks.push(ck("Inspected with aapt2 (valid Android package)", "failed", r.output.lines().take(5).collect::<Vec<_>>().join("\n")));
            valid = false;
        }
        Err(e) => checks.push(ck("Inspected with aapt2 (valid Android package)", "skipped", e.to_string())),
    }
    // compiled manifest: backup settings
    if let Ok(r) = run(&Program::Aapt2(dir.clone(), vec!["dump".into(), "xmltree".into(), "--file".into(), "AndroidManifest.xml".into(), p.clone()]), s, RunOpts { timeout: Duration::from_secs(60), ..Default::default() }).await {
        if r.ok() {
            for l in r.output.lines() {
                if l.contains(":allowBackup(") { info.allow_backup = Some(l.trim_end().ends_with("=true") || l.contains("=0xffffffff")); }
                if l.contains(":dataExtractionRules(") { info.extraction_rules = true; }
            }
            if info.allow_backup.is_none() && r.output.contains("E: application") { info.allow_backup = Some(true); } // Android's default
        }
    }
    info.trackers = scan_trackers(path);
    // apksigner verify
    match run(&Program::Apksigner(dir, vec!["verify".into(), "--verbose".into(), "--print-certs".into(), p]), s, RunOpts { timeout: Duration::from_secs(60), ..Default::default() }).await {
        Ok(r) if r.ok() => {
            let out = r.output;
            let schemes: Vec<String> = out.lines().filter(|l| l.contains("Verified using") && l.trim_end().ends_with("true"))
                .map(|l| l.split("using").nth(1).unwrap_or("").split(':').next().unwrap_or("").trim().to_string()).collect();
            info.signer = out.lines().find(|l| l.contains("certificate DN:")).map(|l| l.split("DN:").nth(1).unwrap_or("").trim().to_string()).unwrap_or_default();
            info.debug_signed = info.signer.contains("CN=Android Debug");
            checks.push(ck("Signature verified (apksigner)", "passed", format!("{} — {}", schemes.join(", "), if info.debug_signed { "debug key (for testing only, not for Google Play)".to_string() } else { info.signer.clone() })));
        }
        Ok(r) => {
            let msg = r.output.lines().take(4).collect::<Vec<_>>().join("\n");
            let unsigned = path.to_string_lossy().contains("unsigned") || msg.contains("Missing META-INF/MANIFEST.MF") || msg.contains("DOES NOT VERIFY");
            checks.push(ck("Signature verified (apksigner)", "failed", if unsigned { "The APK is not signed. Configure a release keystore under Settings > Build > Signing.".into() } else { msg }));
            valid = false;
        }
        Err(e) => checks.push(ck("Signature verified (apksigner)", "skipped", e.to_string())),
    }
    let aapt_ran = checks.iter().any(|c| c.name.starts_with("Inspected with aapt2") && c.status == "passed");
    let signer_ran = checks.iter().any(|c| c.name.starts_with("Signature verified") && c.status == "passed");
    if !aapt_ran || !signer_ran {
        // Without the Android tools we cannot call the APK verified.
        valid = false;
    }
    Validation { valid, checks, info }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn structural_checks() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x.apk");
        std::fs::write(&p, b"").unwrap();
        assert!(!structural(&p).1);
        std::fs::write(&p, b"not a zip").unwrap();
        assert!(!structural(&p).1);
        let f = std::fs::File::create(&p).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let o = zip::write::SimpleFileOptions::default();
        z.start_file("AndroidManifest.xml", o).unwrap();
        z.write_all(&[0x03, 0x00, 0x08, 0x00, 1, 2, 3]).unwrap();
        z.start_file("classes.dex", o).unwrap();
        z.write_all(b"dex\n035").unwrap();
        z.start_file("resources.arsc", o).unwrap();
        z.write_all(b"x").unwrap();
        z.finish().unwrap();
        let (checks, ok) = structural(&p);
        assert!(ok, "{checks:?}");
        // A renamed text file must never pass as an APK
        std::fs::write(&p, b"PK\x03\x04garbage").unwrap();
        assert!(!structural(&p).1);
    }
}
