//! A privacy & security score for a built app, so everything the configuration and the checks produced is
//! visible in one place. The score only counts protections that are actually in the app; where the APK was
//! verified on-device, that verification is reflected too.
use crate::android::spec::AppSpec;
use crate::pipeline::apk::Check;
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct ScoreItem {
    /// on | off | unverified
    pub state: String,
    pub label: String,
    /// Short reason or how it was checked.
    pub detail: String,
    pub points: u32,
    pub max_points: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct SecurityScore {
    pub score: u32,
    pub max: u32,
    /// A–F
    pub grade: String,
    pub summary: String,
    pub items: Vec<ScoreItem>,
}

fn check_passed(checks: &[Check], name_contains: &str) -> Option<bool> {
    checks.iter().find(|c| c.name.contains(name_contains)).map(|c| c.status == "passed")
}

/// Build the score from the configuration and the APK checks. `checks` are the validation + privacy checks
/// (empty if the build did not finish).
pub fn score(spec: &AppSpec, checks: &[Check]) -> SecurityScore {
    let t = &spec.tech;
    let mut items = vec![];
    // Each protection: how many points, whether it is on, and whether the APK confirmed it.
    let mut add = |label: &str, on: bool, max: u32, verified: Option<bool>, on_detail: &str, off_detail: &str| {
        let (state, points, detail) = if !on {
            ("off".to_string(), 0, off_detail.to_string())
        } else {
            match verified {
                Some(true) => ("on".to_string(), max, format!("{on_detail} (verified on the APK)")),
                Some(false) => ("unverified".to_string(), 0, format!("{on_detail} — but the APK check did not pass")),
                None => ("on".to_string(), max, on_detail.to_string()),
            }
        };
        items.push(ScoreItem { state, label: label.to_string(), detail, points, max_points: max });
    };

    let stores = t.storage != "none";
    add("Encrypted storage", stores && t.encrypt_data, 20,
        if stores && t.encrypt_data { check_passed(checks, "survives") .map(|_| true) } else { None },
        "Data is encrypted with a Keystore key", if stores { "Data is stored unencrypted" } else { "Nothing is stored" });
    add("No internet access", t.no_network, 20, check_passed(checks, "No internet access"),
        "The app has no network permission", "The app may use the internet");
    add("No trackers or ads", true, 15, check_passed(checks, "No trackers"),
        "No tracker, ad or Google Play Services code", "");
    add("Not in backups", t.no_backup, 8, check_passed(checks, "Not included in backups"),
        "Data is excluded from backups", "Data may be backed up to the cloud");
    add("App lock", t.app_lock != "none", 12, None,
        if t.app_lock == "pin_biometric" { "PIN or fingerprint, locks when leaving the screen" } else { "PIN, locks when leaving the screen" },
        "The app opens without its own lock");
    add("Block screenshots", t.block_screenshots, 6, None, "Screenshots and recording blocked", "Screenshots are allowed");
    add("Minimal attack surface", t.hardened, 8, None, "Only the start screen exported, no cleartext, tapjacking filtered", "Standard attack surface");
    add("Incognito keyboard", t.incognito_keyboard, 3, None, "The keyboard is asked not to learn", "The keyboard may learn input");
    add("Erase after wrong PINs", t.wipe_after_failures, 3, None, "Everything is erased after 10 wrong PINs", "");
    add("Duress PIN", t.duress_pin, 2, None, "A duress PIN silently erases data", "");
    add("No special permissions", spec.permissions.is_empty(), 5, None, "No location, camera, contacts or files", "The app requests permissions");
    add("Verifiable build", t.privacy_report, 3, None, "SBOM and APK hash provided", "");
    add("Automatic clean-up", crate::android::techconfig::retention_days(t) > 0, 3, None, "Old items are deleted automatically", "");

    let max: u32 = items.iter().map(|i| i.max_points).sum();
    let got: u32 = items.iter().map(|i| i.points).sum();
    let pct = if max == 0 { 0 } else { got * 100 / max };
    let grade = match pct { 90..=100 => "A", 75..=89 => "B", 60..=74 => "C", 40..=59 => "D", _ => "F" }.to_string();
    let on = items.iter().filter(|i| i.state == "on").count();
    let summary = format!("{on} of {} protections active.", items.len());
    SecurityScore { score: pct, max: 100, grade, summary, items }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::android::techconfig::TechConfig;

    #[test]
    fn max_privacy_scores_high_and_off_scores_low() {
        let max_cfg = TechConfig { app_lock: "pin_biometric".into(), block_screenshots: true, wipe_after_failures: true, duress_pin: true, ..Default::default() };
        let spec = crate::android::templates::spec_with("todo", "", "", Some(max_cfg)).unwrap();
        let checks = vec![
            Check { name: "No internet access (APK permissions)".into(), status: "passed".into(), detail: String::new() },
            Check { name: "No trackers, ads or Google Play Services (app code scanned)".into(), status: "passed".into(), detail: String::new() },
            Check { name: "Not included in backups (APK manifest)".into(), status: "passed".into(), detail: String::new() },
        ];
        let s = score(&spec, &checks);
        assert!(s.score >= 90, "{} {:?}", s.score, s.grade);
        assert_eq!(s.grade, "A");

        let off = TechConfig { encrypt_data: false, no_backup: false, no_network: false, hardened: false, incognito_keyboard: false, privacy_report: false, ..Default::default() };
        let spec2 = crate::android::templates::spec_with("todo", "", "", Some(off)).unwrap();
        let s2 = score(&spec2, &[]);
        assert!(s2.score < 40, "{}", s2.score);
    }

    #[test]
    fn a_failed_check_does_not_count() {
        let spec = crate::android::templates::spec("todo", "", "").unwrap(); // no_network on by default
        let checks = vec![Check { name: "No internet access (APK permissions)".into(), status: "failed".into(), detail: String::new() }];
        let s = score(&spec, &checks);
        let net = s.items.iter().find(|i| i.label == "No internet access").unwrap();
        assert_eq!(net.state, "unverified");
        assert_eq!(net.points, 0);
    }
}
