//! Pinned, mutually compatible versions for every generated project (reproducible builds).
//! All of these are Apache-2.0 licensed open-source components.
//! Change them together: AGP needs a minimum Gradle, the Compose compiler plugin must match Kotlin.
pub const GRADLE: &str = "8.11.1";
/// SHA-256 of gradle-8.11.1-bin.zip (from gradle.org/release-checksums), so the wrapper refuses a tampered distribution.
pub const GRADLE_SHA256: &str = "f397b287023acdba1e9f6fc5ea72d22dd63669d59ed4a289a29b1a76eee151c6";
pub const AGP: &str = "8.7.3";
pub const KOTLIN: &str = "2.1.0";
pub const COMPILE_SDK: u32 = 35;
pub const TARGET_SDK: u32 = 35;
pub const MIN_SDK_DEFAULT: u32 = 24;
pub const BUILD_TOOLS: &str = "35.0.0";
pub const COMPOSE_BOM: &str = "2024.12.01";
pub const CORE_KTX: &str = "1.15.0";
pub const LIFECYCLE: &str = "2.8.7";
pub const ACTIVITY_COMPOSE: &str = "1.9.3";
pub const NAVIGATION_COMPOSE: &str = "2.8.5";
pub const JUNIT: &str = "4.13.2";
/// Instrumented tests (run on a device or emulator).
pub const ANDROIDX_TEST_EXT_JUNIT: &str = "1.2.1";
pub const ANDROIDX_TEST_RUNNER: &str = "1.6.2";
pub const ANDROIDX_TEST_CORE: &str = "1.6.1";
pub const JVM_TARGET: &str = "17";

/// Android API level -> marketing version, for the UI.
pub fn android_name(api: u32) -> &'static str {
    match api {
        21 => "5.0 Lollipop", 22 => "5.1", 23 => "6.0 Marshmallow", 24 => "7.0 Nougat", 25 => "7.1",
        26 => "8.0 Oreo", 27 => "8.1", 28 => "9 Pie", 29 => "10", 30 => "11", 31 => "12", 32 => "12L",
        33 => "13", 34 => "14", 35 => "15", 36 => "16", _ => "?",
    }
}
