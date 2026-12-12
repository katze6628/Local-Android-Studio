//! Real system and toolchain status for the dashboard and Settings > System. Nothing here is hardcoded:
//! every value is measured or detected.
use crate::android::versions;
use crate::config::Settings;
use crate::runner::{java_home, sdk_tool};
use serde::Serialize;
use std::path::Path;
use sysinfo::{Disks, System};

#[derive(Serialize)]
pub struct SystemInfo {
    pub os: String,
    pub arch: String,
    pub cpu: String,
    pub cpus: usize,
    pub cpu_usage: f32,
    pub ram_total: u64,
    pub ram_available: u64,
    pub disk_total: u64,
    pub disk_free: u64,
    pub disk_path: String,
}

pub fn system_info(s: &Settings) -> SystemInfo {
    let mut sys = System::new();
    sys.refresh_memory();
    sys.refresh_cpu_all();
    std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    sys.refresh_cpu_usage();
    let os = std::fs::read_to_string("/etc/os-release")
        .ok()
        .and_then(|t| t.lines().find(|l| l.starts_with("PRETTY_NAME=")).map(|l| l[12..].trim_matches('"').to_string()))
        .unwrap_or_else(|| System::long_os_version().unwrap_or_default());
    let (disk_total, disk_free, disk_path) = disk_for(&s.projects_dir);
    SystemInfo {
        os,
        arch: std::env::consts::ARCH.to_string(),
        cpu: sys.cpus().first().map(|c| c.brand().trim().to_string()).unwrap_or_default(),
        cpus: sys.cpus().len(),
        cpu_usage: sys.global_cpu_usage(),
        ram_total: sys.total_memory(),
        ram_available: sys.available_memory(),
        disk_total,
        disk_free,
        disk_path,
    }
}

/// Free space on the disk that holds `path` (or its closest existing parent).
pub fn disk_for(path: &Path) -> (u64, u64, String) {
    let mut p = path.to_path_buf();
    while !p.exists() && p.pop() {}
    let p = p.canonicalize().unwrap_or(p);
    let disks = Disks::new_with_refreshed_list();
    disks
        .list()
        .iter()
        .filter(|d| p.starts_with(d.mount_point()))
        .max_by_key(|d| d.mount_point().as_os_str().len())
        .map(|d| (d.total_space(), d.available_space(), d.mount_point().to_string_lossy().to_string()))
        .unwrap_or((0, 0, p.to_string_lossy().to_string()))
}

#[derive(Serialize)]
pub struct Check {
    pub name: String,
    pub ok: bool,
    pub detail: String,
    pub fix: String,
}

fn check(name: &str, ok: bool, detail: impl Into<String>, fix: &str) -> Check {
    Check { name: name.into(), ok, detail: detail.into(), fix: if ok { String::new() } else { fix.into() } }
}

pub async fn toolchain_status(s: &Settings) -> Vec<Check> {
    let mut out = vec![];
    // Java
    let jh = java_home(s);
    let javac = jh.as_ref().map(|h| h.join("bin/javac"));
    let java_ok = javac.as_ref().map(|p| p.is_file()).unwrap_or(false);
    let java_ver = if java_ok {
        std::process::Command::new(jh.as_ref().unwrap().join("bin/java")).arg("-version").output().ok()
            .map(|o| String::from_utf8_lossy(&o.stderr).lines().next().unwrap_or("").to_string()).unwrap_or_default()
    } else { String::new() };
    out.push(check("Java (OpenJDK)", java_ok, if java_ok { format!("{java_ver} — {}", jh.unwrap().display()) } else { "No JDK with javac found".into() },
        "sudo apt install openjdk-17-jdk   (or openjdk-21-jdk on Debian 13)"));
    // SDK
    let sdk = &s.sdk_dir;
    let platform = sdk.join(format!("platforms/android-{}", versions::COMPILE_SDK));
    out.push(check("Android SDK", sdk.is_dir(), sdk.display().to_string(), "Run ./install.sh, or set the SDK folder in Settings > Android"));
    out.push(check(&format!("SDK Platform android-{}", versions::COMPILE_SDK), platform.is_dir(), platform.display().to_string(),
        &format!("sdkmanager \"platforms;android-{}\"", versions::COMPILE_SDK)));
    let aapt2 = sdk_tool(sdk, "build-tools", "aapt2");
    out.push(check("Build Tools (aapt2, apksigner)", aapt2.is_some() && sdk_tool(sdk, "build-tools", "apksigner").is_some(),
        aapt2.map(|p| p.parent().unwrap().display().to_string()).unwrap_or_else(|| "missing".into()),
        &format!("sdkmanager \"build-tools;{}\"", versions::BUILD_TOOLS)));
    let adb = sdk_tool(sdk, "platform-tools", "adb");
    out.push(check("ADB (platform-tools)", adb.is_some(), adb.map(|p| p.display().to_string()).unwrap_or_else(|| "missing".into()), "sdkmanager platform-tools"));
    let tpl = crate::paths::wrapper_template_dir().join("gradlew");
    out.push(check("Gradle Wrapper template", tpl.is_file(), tpl.display().to_string(), "Run ./install.sh (it prepares the wrapper once)"));
    let emu = sdk_tool(sdk, "emulator", "emulator");
    out.push(Check { name: "Android Emulator (optional)".into(), ok: emu.is_some(),
        detail: emu.map(|p| p.display().to_string()).unwrap_or_else(|| "not installed — not needed to build APKs".into()),
        fix: String::new() });
    let bwrap = crate::security::which("bwrap");
    out.push(Check { name: "bubblewrap sandbox (optional)".into(), ok: bwrap.is_some(),
        detail: bwrap.map(|p| p.display().to_string()).unwrap_or_else(|| "not installed".into()), fix: "sudo apt install bubblewrap".into() });
    out
}

pub fn sdk_licenses_accepted(sdk: &Path) -> bool {
    sdk.join("licenses/android-sdk-license").is_file()
}
