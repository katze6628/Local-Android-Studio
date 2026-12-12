//! Connected devices and the emulator (optional — never needed to build an APK).
//! Runtime results are reported exactly as observed: "installed", "launched", "still running after 5 s",
//! "crashed" — never assumed.
use crate::config::Settings;
use crate::error::{AppError, AppResult};
use crate::runner::{run, RunOpts};
use crate::security::Program;
use serde::Serialize;
use std::path::Path;
use std::time::Duration;

#[derive(Serialize, Clone)]
pub struct Device {
    pub serial: String,
    pub state: String,
    pub model: String,
    pub emulator: bool,
}

fn opts(secs: u64) -> RunOpts<'static> { RunOpts { timeout: Duration::from_secs(secs), ..Default::default() } }

pub async fn devices(s: &Settings) -> AppResult<Vec<Device>> {
    let r = run(&Program::Adb(std::env::temp_dir(), vec!["devices".into(), "-l".into()]), s, opts(20)).await?;
    Ok(r.output.lines().skip(1).filter(|l| !l.trim().is_empty() && !l.starts_with('*')).filter_map(|l| {
        let mut p = l.split_whitespace();
        let serial = p.next()?.to_string();
        let state = p.next().unwrap_or("").to_string();
        let model = l.split_whitespace().find(|x| x.starts_with("model:")).map(|x| x[6..].replace('_', " ")).unwrap_or_default();
        Some(Device { emulator: serial.starts_with("emulator-"), serial, state, model })
    }).collect())
}

fn valid_serial(s: &str) -> bool {
    !s.is_empty() && s.len() < 100 && s.chars().all(|c| c.is_ascii_alphanumeric() || "-_.:".contains(c))
}

pub async fn install(s: &Settings, serial: &str, apk: &Path) -> AppResult<String> {
    if !valid_serial(serial) { return Err(AppError::Security("invalid device id".into())); }
    let r = run(&Program::Adb(std::env::temp_dir(), vec!["-s".into(), serial.into(), "install".into(), "-r".into(), apk.to_string_lossy().into()]), s, opts(180)).await?;
    if r.ok() && r.output.contains("Success") { Ok("Installed".into()) } else { Err(AppError::msg(format!("Installation failed: {}", r.output.trim()))) }
}

#[derive(Serialize)]
pub struct LaunchTest {
    pub installed: bool,
    pub launched: bool,
    pub running_after_5s: bool,
    pub crash_log: String,
    pub summary: String,
}

/// Install, launch, wait 5 seconds and check that the process is still alive and no crash was logged.
pub async fn launch_test(s: &Settings, serial: &str, apk: &Path, package: &str) -> AppResult<LaunchTest> {
    if !valid_serial(serial) || !crate::security::valid_package(package) { return Err(AppError::Security("invalid device or package".into())); }
    let adb = |args: Vec<&str>| Program::Adb(std::env::temp_dir(), [vec!["-s", serial], args].concat().into_iter().map(String::from).collect());
    let mut t = LaunchTest { installed: false, launched: false, running_after_5s: false, crash_log: String::new(), summary: String::new() };
    install(s, serial, apk).await?;
    t.installed = true;
    let _ = run(&adb(vec!["logcat", "-c"]), s, opts(20)).await;
    let r = run(&adb(vec!["shell", "monkey", "-p", package, "-c", "android.intent.category.LAUNCHER", "1"]), s, opts(60)).await?;
    t.launched = r.ok() && r.output.contains("Events injected: 1");
    tokio::time::sleep(Duration::from_secs(5)).await;
    let pid = run(&adb(vec!["shell", "pidof", package]), s, opts(20)).await?;
    t.running_after_5s = pid.ok() && !pid.output.trim().is_empty();
    let crash = run(&adb(vec!["logcat", "-d", "-b", "crash"]), s, opts(30)).await?;
    t.crash_log = crash.output.lines().filter(|l| l.contains(package) || l.contains("FATAL EXCEPTION") || l.contains("AndroidRuntime")).take(60).collect::<Vec<_>>().join("\n");
    t.summary = if t.launched && t.running_after_5s && t.crash_log.is_empty() {
        "Emulator/device launch test passed: the app started and was still running after 5 seconds without a crash.".into()
    } else if !t.crash_log.is_empty() {
        "The app crashed after starting. See the crash log.".into()
    } else if !t.launched {
        "The app was installed but could not be launched.".into()
    } else {
        "The app started but was no longer running after 5 seconds.".into()
    };
    Ok(t)
}

pub async fn avds(s: &Settings) -> AppResult<Vec<String>> {
    let r = run(&Program::Emulator(std::env::temp_dir(), vec!["-list-avds".into()]), s, opts(30)).await?;
    Ok(r.output.lines().map(|l| l.trim().to_string()).filter(|l| !l.is_empty() && !l.contains(' ') && !l.starts_with("INFO")).collect())
}

/// Start an emulator in the background (it keeps running after this returns).
pub fn start_emulator(s: &Settings, avd: &str) -> AppResult<()> {
    if avd.is_empty() || !avd.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c)) {
        return Err(AppError::Security("invalid emulator name".into()));
    }
    let emu = crate::runner::sdk_tool(&s.sdk_dir, "emulator", "emulator").ok_or_else(|| AppError::msg("The Android emulator is not installed (sdkmanager emulator)."))?;
    std::process::Command::new(emu).args(["-avd", avd, "-no-snapshot-save"]).env("ANDROID_HOME", &s.sdk_dir)
        .stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null())
        .spawn().map_err(|e| AppError::msg(format!("Could not start the emulator: {e}")))?;
    Ok(())
}

/// Screenshot of what is on the device screen right now, saved as PNG at `dest`.
pub async fn screenshot(s: &Settings, serial: &str, dest: &Path) -> AppResult<()> {
    if !valid_serial(serial) { return Err(AppError::Security("invalid device id".into())); }
    let adb = |args: &[&str]| Program::Adb(std::env::temp_dir(), [vec!["-s", serial], args.to_vec()].concat().into_iter().map(String::from).collect());
    let r = run(&adb(&["shell", "screencap", "-p", "/sdcard/las-screenshot.png"]), s, opts(30)).await?;
    if !r.ok() { return Err(AppError::msg(format!("The screenshot could not be taken: {}", r.output.trim()))); }
    if let Some(p) = dest.parent() { std::fs::create_dir_all(p)?; }
    let r = run(&adb(&["pull", "/sdcard/las-screenshot.png", &dest.to_string_lossy()]), s, opts(60)).await?;
    let _ = run(&adb(&["shell", "rm", "-f", "/sdcard/las-screenshot.png"]), s, opts(20)).await;
    if !r.ok() || !dest.is_file() { return Err(AppError::msg(format!("The screenshot could not be copied: {}", r.output.trim()))); }
    Ok(())
}

/// Start the installed app (without reinstalling).
pub async fn launch(s: &Settings, serial: &str, package: &str) -> AppResult<()> {
    if !valid_serial(serial) || !crate::security::valid_package(package) { return Err(AppError::Security("invalid device or package".into())); }
    let r = run(&Program::Adb(std::env::temp_dir(), ["-s", serial, "shell", "monkey", "-p", package, "-c", "android.intent.category.LAUNCHER", "1"].iter().map(|x| x.to_string()).collect()), s, opts(60)).await?;
    if r.ok() { Ok(()) } else { Err(AppError::msg(format!("The app could not be started: {}", r.output.trim()))) }
}
