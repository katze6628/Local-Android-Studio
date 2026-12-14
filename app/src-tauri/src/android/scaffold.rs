//! Deterministic project generator.
//!
//! Everything that must be exactly right for a build to succeed (Gradle files, wrapper, manifest, resources,
//! theme, navigation, data layer, shared components) is generated here from the spec, not by the AI.
//! The AI writes the screens (ui/screens/*Screen.kt) on top of this, against a fixed, documented API
//! (see `contract`). This is what makes local models reliable enough to end in a real APK.
use crate::android::icons::glyph_path;
use crate::android::spec::{humanize, lower_camel, repo_property, AppSpec, Entity, Field};
use crate::android::{generic, versions as v};
use crate::error::{AppError, AppResult};
use crate::security::safe_write;
use std::path::{Path, PathBuf};

pub fn fill(t: &str, vars: &[(&str, &str)]) -> String {
    let mut out = t.to_string();
    for (k, val) in vars {
        out = out.replace(&format!("{{{{{k}}}}}"), val);
    }
    out
}

/// Escapes a value for an Android string resource (res/values/strings.xml). This is NOT plain XML escaping:
/// Android requires apostrophes and quotes inside a string resource to be backslash-escaped (`\'`, `\"`),
/// while `&`, `<` and `>` use XML entities. Do not "simplify" this to &apos;/&quot; — the build would break.
pub fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "\\\"").replace('\'', "\\'")
}

pub fn kt_string(s: &str) -> String {
    let mut o = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            '$' => o.push_str("\\$"),
            '\n' => o.push_str("\\n"),
            c if (c as u32) < 32 => {}
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

/// Kotlin source root of the app module.
pub fn src_root(spec: &AppSpec) -> String {
    format!("app/src/main/java/{}", spec.package_path())
}

pub fn screen_file(spec: &AppSpec, id: &str) -> String {
    format!("{}/ui/screens/{id}Screen.kt", src_root(spec))
}

/// Files that are regenerated from the spec on every change (never edited by the AI unless asked).
pub struct Generated {
    pub files: Vec<(String, String)>,
}

pub fn generate(spec: &AppSpec) -> Generated {
    let pkg = spec.package.as_str();
    let root = src_root(spec);
    let mut f: Vec<(String, String)> = vec![];

    f.push(("settings.gradle.kts".into(), fill(SETTINGS_GRADLE, &[("NAME", &spec.name.replace('"', ""))])));
    f.push(("build.gradle.kts".into(), fill(ROOT_GRADLE, &[("AGP", v::AGP), ("KOTLIN", v::KOTLIN)])));
    f.push(("gradle.properties".into(), GRADLE_PROPERTIES.into()));
    f.push(("app/build.gradle.kts".into(), app_gradle(spec)));
    f.push(("app/proguard-rules.pro".into(), proguard_rules(spec)));
    f.push((".gitignore".into(), "/build\n/app/build\n/.gradle\n/local.properties\n/.idea\n*.iml\n/captures\n.externalNativeBuild\n.cxx\n".into()));
    f.push(("app/src/main/AndroidManifest.xml".into(), manifest(spec)));
    f.push(("app/src/main/res/values/strings.xml".into(),
        format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<resources>\n    <string name=\"app_name\">{}</string>\n</resources>\n", xml_escape(&spec.name))));
    let (light, dark) = crate::android::colors::schemes_with_background(&spec.primary_color, &spec.secondary_color, &spec.design.style, spec.background_color.as_deref());
    let bg_light = light.entries.iter().find(|e| e.0 == "background").unwrap().1.hex();
    let bg_dark = dark.entries.iter().find(|e| e.0 == "background").unwrap().1.hex();
    f.push(("app/src/main/res/values/colors.xml".into(), format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<resources>\n    <color name=\"ic_launcher_background\">{}</color>\n    <color name=\"window_background\">{}</color>\n</resources>\n",
        spec.primary_color, bg_light)));
    f.push(("app/src/main/res/values-night/colors.xml".into(), format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<resources>\n    <color name=\"window_background\">{bg_dark}</color>\n</resources>\n")));
    f.push(("app/src/main/res/values/themes.xml".into(), THEMES_XML.into()));
    f.push(("app/src/main/res/values-night/themes.xml".into(), THEMES_XML.into()));
    let glyph = glyph_path(&spec.icon_glyph);
    let fg = crate::android::colors::Rgb::parse(&spec.primary_color).on().hex();
    f.push(("app/src/main/res/drawable/ic_launcher_foreground.xml".into(), fill(ICON_FOREGROUND, &[("PATH", glyph), ("FG", &fg)])));
    // Android 7.x: a vector drawable; Android 8+: an adaptive icon with the same glyph.
    f.push(("app/src/main/res/drawable/ic_launcher.xml".into(), fill(ICON_LEGACY, &[("PATH", glyph), ("FG", &fg), ("BG", &spec.primary_color)])));
    f.push(("app/src/main/res/drawable-anydpi-v26/ic_launcher.xml".into(), ICON_ADAPTIVE.into()));

    // Kotlin
    f.push((format!("{root}/MainActivity.kt"), main_activity(spec)));
    let t = &spec.tech;
    if t.app_lock != "none" {
        f.push((format!("{root}/security/AppLock.kt"), fill(include_str!("kt/AppLock.kt"), &[("PKG", pkg),
            ("WIPE_AFTER", if t.wipe_after_failures { "10" } else { "0" }), ("DURESS", if t.duress_pin { "true" } else { "false" }),
            ("BIOMETRIC", if t.app_lock == "pin_biometric" { "true" } else { "false" })])));
        let bio = t.app_lock == "pin_biometric";
        f.push((format!("{root}/security/LockScreen.kt"), fill(include_str!("kt/LockScreen.kt"), &[("PKG", pkg),
            ("BIOMETRIC_IMPORTS", if bio { BIOMETRIC_IMPORTS } else { "" }),
            ("BIOMETRIC_AUTO", if bio { "    LaunchedEffect(Unit) { showBiometricPrompt(context) }" } else { "    context.hashCode()" }),
            ("BIOMETRIC_BUTTON", if bio { BIOMETRIC_BUTTON } else { "" }),
            ("BIOMETRIC_HELPER", if bio { BIOMETRIC_HELPER } else { "" }),
            ("DURESS_DOC", if t.duress_pin { " and manage the duress PIN" } else { "" })])));
    }
    if t.incognito_keyboard {
        f.push((format!("{root}/security/Incognito.kt"), fill(include_str!("kt/Incognito.kt"), &[("PKG", pkg)])));
    }
    if t.hardened {
        f.push(("app/src/main/res/xml/network_security_config.xml".into(), include_str!("kt/NetworkSecurityConfig.xml").into()));
    }
    f.push((format!("{root}/data/AppData.kt"), app_data(spec)));
    let settings_enc = if spec.tech.storage != "none" && spec.tech.encrypt_data { "true" } else { "false" };
    f.push((format!("{root}/data/AppSettings.kt"), fill(APP_SETTINGS, &[("PKG", pkg), ("THEME", &spec.theme_mode), ("ENCRYPT", settings_enc)])));
    if spec.has_auth() {
        f.push((format!("{root}/data/AuthStore.kt"), fill(AUTH_STORE, &[("PKG", pkg)])));
    }
    for e in &spec.entities {
        f.push((format!("{root}/data/model/{}.kt", e.name), model(spec, e)));
        f.push((format!("{root}/data/{}Repository.kt", e.name), repository(spec, e)));
        if spec.tech.architecture == "mvvm" {
            f.push((format!("{root}/ui/viewmodel/{}ViewModel.kt", e.name), view_model(spec, e)));
        }
    }
    f.push((format!("{root}/navigation/Navigation.kt"), navigation(spec)));
    f.push((format!("{root}/ui/theme/Color.kt"), color_kt(spec)));
    f.push((format!("{root}/ui/theme/Tokens.kt"), tokens_kt(spec)));
    f.push((format!("{root}/ui/theme/Type.kt"), type_kt(spec)));
    f.push((format!("{root}/ui/theme/Theme.kt"), fill(THEME_KT, &[("PKG", pkg), ("DYNAMIC", if spec.design.dynamic_color { "true" } else { "false" })])));
    f.push((format!("{root}/ui/components/Components.kt"), fill(COMPONENTS_KT, &[("PKG", pkg)])));
    f.push((format!("{root}/util/Formatters.kt"), fill(FORMATTERS_KT, &[("PKG", pkg)])));
    f.push((format!("{root}/util/Crypto.kt"), fill(CRYPTO_KT, &[("PKG", pkg)])));
    if spec.tech.no_backup {
        f.push(("app/src/main/res/xml/data_extraction_rules.xml".into(), DATA_EXTRACTION_RULES.into()));
    }
    if spec.tech.privacy_report {
        f.push(("PRIVACY.md".into(), privacy_report(spec)));
    }
    // F-Droid / fastlane metadata, so the app is ready to publish as a FOSS app.
    f.push(("fastlane/metadata/android/en-US/title.txt".into(), format!("{}
", spec.name)));
    let short = if spec.description.is_empty() { spec.name.clone() } else { spec.description.chars().take(80).collect() };
    f.push(("fastlane/metadata/android/en-US/short_description.txt".into(), format!("{short}
")));
    f.push(("fastlane/metadata/android/en-US/full_description.txt".into(), full_description(spec)));
    f.push(("LICENSE".into(), mit_license(spec)));
    if spec.tech.unit_tests {
        f.push((format!("app/src/test/java/{}/FormattersTest.kt", spec.package_path()), fill(FORMATTERS_TEST, &[("PKG", pkg)])));
    }
    if spec.tech.ui_tests {
        f.push((format!("app/src/androidTest/java/{}/PersistenceTest.kt", spec.package_path()), persistence_test(spec)));
        f.push((format!("app/src/androidTest/java/{}/AppUiTest.kt", spec.package_path()), ui_test(spec)));
        if let Some(src) = game_behavior_test(spec) {
            f.push((format!("app/src/androidTest/java/{}/GameBehaviorTest.kt", spec.package_path()), src));
        }
    }
    f.push((".las/spec.json".into(), serde_json::to_string_pretty(spec).unwrap()));
    f.push(("README.md".into(), project_readme(spec)));
    Generated { files: f }
}

/// Write the generated files into `dir`. Screen files are only written when missing (baseline), unless
/// `reset_screens` is true. Copies the Gradle wrapper and writes local.properties.
pub fn write_project(dir: &Path, spec: &AppSpec, sdk_dir: &Path, wrapper_template: &Path, reset_screens: bool) -> AppResult<Vec<String>> {
    std::fs::create_dir_all(dir)?;
    let mut written = vec![];
    for (rel, content) in generate(spec).files {
        let p = dir.join(&rel);
        safe_write(&p, content.as_bytes())?;
        written.push(rel);
    }
    for s in &spec.screens {
        let rel = screen_file(spec, &s.id);
        let p = dir.join(&rel);
        if reset_screens || !p.exists() {
            safe_write(&p, generic::baseline_screen(spec, s).as_bytes())?;
            written.push(rel);
        }
    }
    // Remove screen files that are no longer in the spec.
    let screens_dir = dir.join(src_root(spec)).join("ui/screens");
    if let Ok(rd) = std::fs::read_dir(&screens_dir) {
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if let Some(id) = n.strip_suffix("Screen.kt") {
                if spec.screen(id).is_none() {
                    let _ = std::fs::remove_file(e.path());
                }
            }
        }
    }
    // Remove generated files that the configuration no longer asks for (e.g. tests turned off).
    let generated_now: std::collections::HashSet<String> = written.iter().cloned().collect();
    let pkg_path = spec.package_path();
    let mut stale: Vec<PathBuf> = vec![];
    for (folder, file_suffix) in [(format!("app/src/test/java/{pkg_path}"), "Test.kt"), (format!("app/src/androidTest/java/{pkg_path}"), "Test.kt"),
        (format!("{}/ui/viewmodel", src_root(spec)), "ViewModel.kt")] {
        if let Ok(rd) = std::fs::read_dir(dir.join(&folder)) {
            for e in rd.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                let ours = if file_suffix == "Test.kt" { ["FormattersTest.kt", "PersistenceTest.kt", "AppUiTest.kt"].contains(&n.as_str()) } else { n.ends_with(file_suffix) };
                if ours && !generated_now.contains(&format!("{folder}/{n}")) { stale.push(e.path()); }
            }
        }
    }
    for p in stale { let _ = std::fs::remove_file(&p); }
    for folder in [format!("app/src/test/java/{pkg_path}"), format!("app/src/androidTest/java/{pkg_path}"), format!("{}/ui/viewmodel", src_root(spec))] {
        let _ = std::fs::remove_dir(dir.join(&folder)); // only removes the folder when it is empty
    }
    if let Some(png) = &spec.custom_icon_png {
        let png_dst = dir.join("app/src/main/res/drawable/ic_launcher_custom.png");
        let xml_dst = dir.join("app/src/main/res/drawable/ic_launcher_custom.xml");
        let data = std::fs::read(PathBuf::from(png)).unwrap_or_default();
        if data.len() > 8 && &data[..8] == b"\x89PNG\r\n\x1a\n" && data.len() < 5_000_000 {
            safe_write(&png_dst, &data)?;
            let _ = std::fs::remove_file(&xml_dst);
        } else if !png_dst.is_file() {
            // The chosen picture is gone or not a PNG: keep the build working with the generated icon.
            let legacy = std::fs::read(dir.join("app/src/main/res/drawable/ic_launcher.xml"))?;
            safe_write(&xml_dst, &legacy)?;
        }
    }
    safe_write(&dir.join("local.properties"), format!("sdk.dir={}\n", sdk_dir.display()).as_bytes())?;
    copy_wrapper(dir, wrapper_template)?;
    Ok(written)
}

pub fn copy_wrapper(dir: &Path, tpl: &Path) -> AppResult<()> {
    let files = ["gradlew", "gradlew.bat", "gradle/wrapper/gradle-wrapper.jar", "gradle/wrapper/gradle-wrapper.properties"];
    if !tpl.join("gradlew").is_file() {
        return Err(AppError::msg(format!(
            "The Gradle wrapper template is missing ({}). Run ./install.sh or ./setup-check.sh --repair.", tpl.display())));
    }
    for f in files {
        let src = tpl.join(f);
        if !src.is_file() { continue; }
        let dst = dir.join(f);
        if let Some(p) = dst.parent() { std::fs::create_dir_all(p)?; }
        std::fs::copy(&src, &dst)?;
    }
    // Pin the Gradle version for reproducible builds.
    let props = dir.join("gradle/wrapper/gradle-wrapper.properties");
    let text = format!(
        "distributionBase=GRADLE_USER_HOME\ndistributionPath=wrapper/dists\ndistributionUrl=https\\://services.gradle.org/distributions/gradle-{}-bin.zip\ndistributionSha256Sum={}\nnetworkTimeout=10000\nvalidateDistributionUrl=true\nzipStoreBase=GRADLE_USER_HOME\nzipStorePath=wrapper/dists\n",
        v::GRADLE, v::GRADLE_SHA256);
    safe_write(&props, text.as_bytes())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(dir.join("gradlew"), std::fs::Permissions::from_mode(0o755))?;
    }
    Ok(())
}

// ------------------------------------------------------------------ Gradle

const SETTINGS_GRADLE: &str = r#"pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "{{NAME}}"
include(":app")
"#;

const ROOT_GRADLE: &str = r#"// Generated by Local Android Studio. Versions are pinned for reproducible builds.
plugins {
    id("com.android.application") version "{{AGP}}" apply false
    id("org.jetbrains.kotlin.android") version "{{KOTLIN}}" apply false
    id("org.jetbrains.kotlin.plugin.compose") version "{{KOTLIN}}" apply false
}
"#;

const GRADLE_PROPERTIES: &str = "org.gradle.jvmargs=-Xmx2048m -Dfile.encoding=UTF-8\norg.gradle.caching=true\nandroid.useAndroidX=true\nandroid.nonTransitiveRClass=true\nkotlin.code.style=official\n";

fn app_gradle(spec: &AppSpec) -> String {
    format!(r#"import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {{
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}}

android {{
    namespace = "{pkg}"
    compileSdk = {compile}

    defaultConfig {{
        applicationId = "{pkg}"
        minSdk = {min}
        targetSdk = {target}
        versionCode = 1
        versionName = "1.0"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }}

    // Release signing is configured by Local Android Studio through environment variables, so that no
    // password is ever written into the project.
    signingConfigs {{
        create("release") {{
            val ks = System.getenv("LAS_KEYSTORE")
            if (ks != null) {{
                storeFile = file(ks)
                storePassword = System.getenv("LAS_KEYSTORE_PASSWORD")
                keyAlias = System.getenv("LAS_KEY_ALIAS")
                keyPassword = System.getenv("LAS_KEY_PASSWORD")
            }}
        }}
    }}

    buildTypes {{
        release {{
            isMinifyEnabled = {minify}
            isShrinkResources = {minify}
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            if (System.getenv("LAS_KEYSTORE") != null) {{
                signingConfig = signingConfigs.getByName("release")
            }}
        }}
    }}
    compileOptions {{
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }}
    buildFeatures {{
        compose = true
    }}
    testOptions {{
        unitTests.isReturnDefaultValues = true
    }}
    packaging {{
        resources {{
            excludes += "/META-INF/{{AL2.0,LGPL2.1}}"
        }}
    }}
}}

kotlin {{
    compilerOptions {{
        jvmTarget.set(JvmTarget.JVM_{jvm})
    }}
}}

dependencies {{
    val composeBom = platform("androidx.compose:compose-bom:{bom}")
    implementation(composeBom)
    implementation("androidx.core:core-ktx:{core}")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:{lifecycle}")
    implementation("androidx.lifecycle:lifecycle-runtime-compose:{lifecycle}")
    implementation("androidx.activity:activity-compose:{activity}")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-graphics")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-core")
    implementation("androidx.navigation:navigation-compose:{nav}")
{extra}{extra2}    debugImplementation("androidx.compose.ui:ui-tooling")
    testImplementation("junit:junit:{junit}")
    androidTestImplementation("androidx.test.ext:junit:{tx}")
    androidTestImplementation("androidx.test:runner:{trun}")
    androidTestImplementation("androidx.test:core:{tcore}")
{uitest}}}
"#, extra = if spec.tech.architecture == "mvvm" {
            format!("    implementation(\"androidx.lifecycle:lifecycle-viewmodel-compose:{}\")\n", v::LIFECYCLE)
        } else { String::new() },
        extra2 = if spec.tech.app_lock == "pin_biometric" { "    implementation(\"androidx.biometric:biometric:1.1.0\")\n" } else { "" },
        uitest = if spec.tech.ui_tests {
            "    androidTestImplementation(composeBom)\n    androidTestImplementation(\"androidx.compose.ui:ui-test-junit4\")\n    debugImplementation(\"androidx.compose.ui:ui-test-manifest\")\n".to_string()
        } else { String::new() }, tx = v::ANDROIDX_TEST_EXT_JUNIT, trun = v::ANDROIDX_TEST_RUNNER, tcore = v::ANDROIDX_TEST_CORE, pkg = spec.package, compile = v::COMPILE_SDK, min = spec.min_sdk, target = spec.target_sdk, jvm = v::JVM_TARGET,
        bom = v::COMPOSE_BOM, core = v::CORE_KTX, lifecycle = v::LIFECYCLE, activity = v::ACTIVITY_COMPOSE,
        nav = v::NAVIGATION_COMPOSE, junit = v::JUNIT, minify = if spec.tech.hardened { "true" } else { "false" })
}

/// R8/ProGuard rules for release builds. When the app is hardened, release builds are shrunk and obfuscated,
/// and every android.util.Log call is removed so nothing is ever written to the system log.
fn proguard_rules(spec: &AppSpec) -> String {
    let mut o = String::from("# Release build rules (generated by Local Android Studio).\n");
    if spec.tech.hardened {
        o.push_str(r#"
# Remove all logging from release builds (no personal data can leak into logcat).
-assumenosideeffects class android.util.Log {
    public static *** d(...);
    public static *** v(...);
    public static *** i(...);
    public static *** w(...);
    public static *** e(...);
    public static *** wtf(...);
}
-assumenosideeffects class java.io.PrintStream {
    public void println(...);
    public void print(...);
}

# Keep the data model classes (used by JSON storage via reflection-free code, but keep names tidy).
-keepclassmembers class **.data.model.** { *; }

# Compose and Kotlin are handled by their bundled rules; no extra keep rules are needed.
"#);
    } else {
        o.push_str("# Minification is off for this configuration; nothing to strip.\n");
    }
    o
}

fn manifest(spec: &AppSpec) -> String {
    let perms: String = spec.permissions.iter().map(|p| format!("    <uses-permission android:name=\"{p}\" />\n")).collect();
    let orient = match spec.orientation.as_str() {
        "portrait" => "\n            android:screenOrientation=\"portrait\"",
        "landscape" => "\n            android:screenOrientation=\"landscape\"",
        _ => "",
    };
    let icon = if spec.custom_icon_png.is_some() { "@drawable/ic_launcher_custom" } else { "@drawable/ic_launcher" };
    let round = icon;
    // "No internet access": also remove network permissions that a library might add during manifest merging.
    let deny = if spec.tech.no_network {
        "    <!-- Configuration: no internet access. These lines also remove the permissions if a library asks for them. -->\n    <uses-permission android:name=\"android.permission.INTERNET\" tools:node=\"remove\" />\n    <uses-permission android:name=\"android.permission.ACCESS_NETWORK_STATE\" tools:node=\"remove\" />\n"
    } else { "" };
    let hardened_app = if spec.tech.hardened {
        "\n        android:usesCleartextTraffic=\"false\"\n        android:networkSecurityConfig=\"@xml/network_security_config\""
    } else { "" };
    let hardened_activity = if spec.tech.hardened { "\n            android:taskAffinity=\"\"" } else { "" };
    let backup = if spec.tech.no_backup {
        "android:allowBackup=\"false\"\n        android:fullBackupContent=\"false\"\n        android:dataExtractionRules=\"@xml/data_extraction_rules\""
    } else { "android:allowBackup=\"true\"" };
    format!(r#"<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    xmlns:tools="http://schemas.android.com/tools">
{perms}{deny}
    <application
        {backup}{hardened_app}
        android:icon="{icon}"
        android:roundIcon="{round}"
        android:label="@string/app_name"
        android:supportsRtl="true"
        android:theme="@style/Theme.App">
        <activity
            android:name=".MainActivity"
            android:exported="true"{hardened_activity}{orient}
            android:windowSoftInputMode="adjustResize">
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
        </activity>
    </application>
</manifest>
"#)
}

const THEMES_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<resources>
    <!-- The window theme; the real UI theme is Jetpack Compose (ui/theme/Theme.kt). -->
    <style name="Theme.App" parent="android:Theme.Material.NoActionBar">
        <item name="android:windowBackground">@color/window_background</item>
    </style>
</resources>
"#;

const ICON_FOREGROUND: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="108dp"
    android:height="108dp"
    android:viewportWidth="108"
    android:viewportHeight="108">
    <group android:scaleX="2.0" android:scaleY="2.0" android:translateX="30" android:translateY="30">
        <path android:fillColor="{{FG}}" android:pathData="{{PATH}}" />
    </group>
</vector>
"#;

/// Before Android 8 there are no adaptive icons: a rounded square with the glyph.
const ICON_LEGACY: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="48dp"
    android:height="48dp"
    android:viewportWidth="48"
    android:viewportHeight="48">
    <path android:fillColor="{{BG}}" android:pathData="M10,2h28a8,8 0,0 1,8 8v28a8,8 0,0 1,-8 8h-28a8,8 0,0 1,-8 -8v-28a8,8 0,0 1,8 -8z" />
    <group android:scaleX="1.25" android:scaleY="1.25" android:translateX="9" android:translateY="9">
        <path android:fillColor="{{FG}}" android:pathData="{{PATH}}" />
    </group>
</vector>
"#;

const ICON_ADAPTIVE: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<adaptive-icon xmlns:android="http://schemas.android.com/apk/res/android">
    <background android:drawable="@color/ic_launcher_background" />
    <foreground android:drawable="@drawable/ic_launcher_foreground" />
</adaptive-icon>
"#;

// ------------------------------------------------------------------ Kotlin

const BIOMETRIC_IMPORTS: &str = "import androidx.biometric.BiometricManager\nimport androidx.biometric.BiometricPrompt\nimport androidx.core.content.ContextCompat\nimport androidx.fragment.app.FragmentActivity\n";

const BIOMETRIC_BUTTON: &str = "            if (canUseBiometrics(context)) {\n                Spacer(Modifier.height(8.dp))\n                TextButton(onClick = { showBiometricPrompt(context) }) { Text(\"Use fingerprint\") }\n            }";

const BIOMETRIC_HELPER: &str = r#"
private fun canUseBiometrics(context: Context): Boolean =
    BiometricManager.from(context).canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_STRONG) == BiometricManager.BIOMETRIC_SUCCESS

/** Strong (class 3) biometrics only; the PIN stays available as the fallback. */
private fun showBiometricPrompt(context: Context) {
    val activity = context.findActivity() as? FragmentActivity ?: return
    if (!canUseBiometrics(context) || AppLock.waitSeconds() > 0) return
    val prompt = BiometricPrompt(activity, ContextCompat.getMainExecutor(activity), object : BiometricPrompt.AuthenticationCallback() {
        override fun onAuthenticationSucceeded(result: BiometricPrompt.AuthenticationResult) {
            AppLock.unlockWithBiometrics()
        }
    })
    prompt.authenticate(
        BiometricPrompt.PromptInfo.Builder()
            .setTitle("Unlock")
            .setSubtitle("Confirm it's you")
            .setNegativeButtonText("Use PIN")
            .setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_STRONG)
            .build(),
    )
}
"#;

fn main_activity(spec: &AppSpec) -> String {
    let t = &spec.tech;
    let pkg = &spec.package;
    let lock = t.app_lock != "none";
    let base = if t.app_lock == "pin_biometric" { "FragmentActivity" } else { "ComponentActivity" };
    let base_import = if t.app_lock == "pin_biometric" { "import androidx.fragment.app.FragmentActivity" } else { "import androidx.activity.ComponentActivity" };
    let mut imports = vec![base_import.to_string()];
    if t.block_screenshots { imports.push("import android.view.WindowManager".into()); }
    if lock { imports.push(format!("import {pkg}.security.AppLock\nimport {pkg}.security.LockGate")); }
    if t.incognito_keyboard { imports.push(format!("import {pkg}.security.IncognitoKeyboard")); }
    let mut body = "AppRoot()".to_string();
    if lock { body = format!("LockGate {{ {body} }}"); }
    if t.incognito_keyboard { body = format!("IncognitoKeyboard {{ {body} }}"); }
    format!(r#"package {pkg}

import android.os.Bundle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
{imports}
import {pkg}.data.AppData
import {pkg}.navigation.AppRoot
import {pkg}.ui.theme.AppTheme

/** The app's only activity. Security settings from the configuration are applied here. */
class MainActivity : {base}() {{
    override fun onCreate(savedInstanceState: Bundle?) {{
        super.onCreate(savedInstanceState)
{secure}        AppData.init(applicationContext)
{lock_init}        enableEdgeToEdge()
{touch}        setContent {{
            AppTheme {{
                {body}
            }}
        }}
    }}
{on_stop}}}
"#,
        imports = imports.join("\n"),
        secure = if t.block_screenshots { "        // Configuration: no screenshots, recordings or preview in recent apps.\n        window.setFlags(WindowManager.LayoutParams.FLAG_SECURE, WindowManager.LayoutParams.FLAG_SECURE)\n" } else { "" },
        lock_init = if lock { "        AppLock.init(applicationContext)\n" } else { "" },
        touch = if t.hardened { "        // Configuration: ignore taps while another app draws over this one (tapjacking).\n        window.decorView.filterTouchesWhenObscured = true\n" } else { "" },
        on_stop = if lock { "\n    /** The app locks whenever it leaves the screen. */\n    override fun onStop() {\n        super.onStop()\n        if (!isChangingConfigurations) AppLock.lock()\n    }\n" } else { "" })
}


fn app_data(spec: &AppSpec) -> String {
    let mut repos = String::new();
    for e in &spec.entities {
        repos.push_str(&format!("    /** All {} items, saved on the device. */\n    val {}: {}Repository by lazy {{ {}Repository(context) }}\n",
            humanize(&e.name).to_lowercase(), repo_property(&e.name), e.name, e.name));
    }
    let auth = if spec.has_auth() { "    /** Local accounts (stored on this device only). */\n    val auth: AuthStore by lazy { AuthStore(context) }\n" } else { "" };
    format!(r#"package {pkg}.data

import android.content.Context

/**
 * Entry point to all app data. Everything is stored locally on the device, so it is still there after
 * the app is restarted. Call AppData.init(context) once (MainActivity does this).
 */
object AppData {{
    private lateinit var appContext: Context
    val context: Context get() = appContext

    fun init(context: Context) {{
        if (!::appContext.isInitialized) appContext = context.applicationContext
    }}

    val settings: AppSettings by lazy {{ AppSettings(context) }}
{auth}{repos}
    /**
     * Deletes everything the app has stored: all items, settings{auth_doc}, files and the encryption key
     * (so nothing that might be left behind can be decrypted). Cannot be undone.
     */
    fun eraseAll(keepLock: Boolean = false) {{
{clears}        settings.clearAll()
{auth_clear}        context.filesDir.listFiles()?.forEach {{ it.deleteRecursively() }}
        {pkg}.util.Crypto.destroyKey()
{lock_reset}    }}
}}
"#, pkg = spec.package,
        auth_doc = if spec.has_auth() { ", accounts" } else { "" },
        clears = spec.entities.iter().map(|e| format!("        {}.clear()\n", repo_property(&e.name))).collect::<String>(),
        auth_clear = if spec.has_auth() { "        auth.clearAll()\n" } else { "" },
        lock_reset = if spec.tech.app_lock != "none" { format!("        if (!keepLock) {}.security.AppLock.reset()\n", spec.package) } else { String::new() })
}

const APP_SETTINGS: &str = include_str!("kt/AppSettings.kt");

const AUTH_STORE: &str = include_str!("kt/AuthStore.kt");

const CRYPTO_KT: &str = include_str!("kt/Crypto.kt");

const DATA_EXTRACTION_RULES: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<!-- Configuration "No backups": nothing of this app is copied to cloud backups or to a new phone. -->
<data-extraction-rules>
    <cloud-backup>
        <exclude domain="root" />
        <exclude domain="file" />
        <exclude domain="database" />
        <exclude domain="sharedpref" />
        <exclude domain="external" />
    </cloud-backup>
    <device-transfer>
        <exclude domain="root" />
        <exclude domain="file" />
        <exclude domain="database" />
        <exclude domain="sharedpref" />
        <exclude domain="external" />
    </device-transfer>
</data-extraction-rules>
"#;

/// PRIVACY.md: what the app stores and what it can not do, generated from the plan and the configuration.
fn privacy_report(spec: &AppSpec) -> String {
    let t = &spec.tech;
    let mut o = format!("# Privacy — {}\n\nGenerated by Local Android Studio from the app's plan and configuration. The statements marked\n“checked” are verified automatically after every build.\n\n## What the app stores\n\n", spec.name);
    if spec.entities.is_empty() { o.push_str("Only its settings.\n"); }
    for e in &spec.entities {
        let fields: Vec<String> = e.fields.iter().map(|f| f.label.clone()).collect();
        o.push_str(&format!("* **{}**: {}\n", humanize(&e.name), fields.join(", ")));
    }
    if spec.has_auth() { o.push_str("* **Accounts**: name, e-mail address and a PBKDF2 hash of the password (never the password itself)\n"); }
    o.push_str("* **Settings**: theme and preferences\n\n## Where and how\n\n");
    o.push_str(match (t.storage.as_str(), t.encrypt_data) {
        ("none", _) => "* Nothing is saved: everything is gone when the app is closed.\n",
        (_, true) => "* Only on this phone, in the app's private storage.\n* **Encrypted** with AES-256-GCM. The key is created inside the Android Keystore and never leaves it (checked on a test device: the saved file is unreadable).\n",
        _ => "* Only on this phone, in the app's private storage (not encrypted).\n",
    });
    o.push_str(if t.no_backup { "* **Not included in backups** and not copied to a new phone (checked in the app's manifest).\n" }
        else { "* Android may include the data in backups.\n" });
    o.push_str("\n## What the app can not do\n\n");
    if t.no_network { o.push_str("* **No internet access**: the app has no network permission, so it cannot send data anywhere (checked in the APK).\n"); }
    o.push_str("* **No trackers, analytics, ads or Google Play Services** (checked by scanning the app's code after the build).\n");
    if spec.permissions.is_empty() { o.push_str("* **No special permissions** (no location, camera, contacts, …).\n"); }
    else { o.push_str(&format!("* Permissions it asks for: {}\n", spec.permissions.iter().map(|p| p.trim_start_matches("android.permission.")).collect::<Vec<_>>().join(", "))); }
    o.push_str("\n## Your control\n\n");
    if t.wipe_button { o.push_str("* **Settings › Erase all data** deletes every item, every setting and the encryption key.\n"); }
    o.push_str("* Uninstalling the app removes all of its data.\n");
    o.push_str("\n## Verify this app\n\n* A full list of components is in SBOM.md (every part is free and open source).\n* The build is reproducible: building this source again produces the same APK, so you can check that the APK matches the source.\n* The APK's SHA-256 is in SBOM.md and build-info.json; check your download with `sha256sum`.\n");
    o
}


pub fn kt_type(f: &Field) -> &'static str {
    match f.ty.as_str() { "Int" => "Int", "Long" | "Date" | "Relation" => "Long", "Double" => "Double", "Boolean" => "Boolean", _ => "String" }
}

pub fn kt_default(f: &Field) -> String {
    match f.ty.as_str() {
        "Int" => "0".into(), "Long" | "Relation" => "0L".into(), "Date" => "System.currentTimeMillis()".into(), "Double" => "0.0".into(),
        "Boolean" => "false".into(), "Choice" => kt_string(f.options.first().map(|x| x.as_str()).unwrap_or("")),
        _ => "\"\"".into(),
    }
}

fn model(spec: &AppSpec, e: &Entity) -> String {
    let mut props = String::from("    val id: Long = 0L,\n");
    for f in &e.fields {
        props.push_str(&format!("    val {}: {} = {},\n", f.name, kt_type(f), kt_default(f)));
    }
    props.push_str("    val createdAt: Long = System.currentTimeMillis(),\n");
    let mut to = String::from("        put(\"id\", id)\n");
    let mut from = String::from("            id = o.optLong(\"id\", 0L),\n");
    for f in &e.fields {
        to.push_str(&format!("        put(\"{0}\", {0})\n", f.name));
        let getter = match f.ty.as_str() {
            "Int" => format!("o.optInt(\"{}\", 0)", f.name),
            "Long" | "Relation" => format!("o.optLong(\"{}\", 0L)", f.name),
            "Choice" => format!("o.optString(\"{}\", {})", f.name, kt_default(f)),
            "Date" => format!("o.optLong(\"{}\", System.currentTimeMillis())", f.name),
            "Double" => format!("o.optDouble(\"{}\", 0.0).let {{ if (it.isNaN()) 0.0 else it }}", f.name),
            "Boolean" => format!("o.optBoolean(\"{}\", false)", f.name),
            _ => format!("o.optString(\"{}\", \"\")", f.name),
        };
        from.push_str(&format!("            {} = {},\n", f.name, getter));
    }
    to.push_str("        put(\"createdAt\", createdAt)\n");
    from.push_str("            createdAt = o.optLong(\"createdAt\", System.currentTimeMillis()),\n");
    let fields_doc: String = e.fields.iter().map(|f| format!(" *  - {}: {}{}{}\n", f.name, f.ty,
        match f.ty.as_str() { "Choice" => format!(" (one of: {})", f.options.join(", ")), "Relation" => format!(" (id of a {}, 0 = none)", f.target.clone().unwrap_or_default()), _ => String::new() },
        if f.required { " (required)" } else { "" })).collect();
    format!(r#"package {pkg}.data.model

import org.json.JSONObject

/**
 * {name}
{fields_doc} */
data class {name}(
{props}) {{
    fun toJson(): JSONObject = JSONObject().apply {{
{to}    }}

    companion object {{
        fun fromJson(o: JSONObject): {name} = {name}(
{from}        )
    }}
}}
"#, pkg = spec.package, name = e.name)
}

fn repository(spec: &AppSpec, e: &Entity) -> String {
    let file = format!("{}.json", lower_camel(&e.name));
    let persist = if spec.tech.storage == "none" { "false" } else { "true" };
    let encrypt = if spec.tech.storage != "none" && spec.tech.encrypt_data { "true" } else { "false" };
    let doc = if spec.tech.storage == "none" {
        "Keeps {{E}} items in memory only (configuration: no database), so they are gone when the app closes."
    } else if encrypt == "true" {
        "Stores {{E}} items in an encrypted file (AES-256-GCM, key in the Android Keystore) in the app's private storage, so they survive app restarts and cannot be read outside the app."
    } else {
        "Stores {{E}} items in a JSON file in the app's private storage, so they survive app restarts."
    };
    let retention = crate::android::techconfig::retention_days(&spec.tech).to_string();
    fill(&REPOSITORY.replace("{{DOC}}", doc), &[("PKG", &spec.package), ("E", &e.name), ("FILE", &file), ("PERSIST", persist), ("ENCRYPT", encrypt), ("RETENTION", &retention)])
}

const REPOSITORY: &str = include_str!("kt/Repository.kt");

fn navigation(spec: &AppSpec) -> String {
    let pkg = &spec.package;
    let mut routes = String::new();
    for s in &spec.screens {
        routes.push_str(&format!("    const val {0} = \"{0}\"\n", s.id));
    }
    let home = spec.screens.iter().find(|s| s.kind == "dashboard").or_else(|| spec.bottom_nav().into_iter().next())
        .or_else(|| spec.screens.iter().find(|s| !matches!(s.kind.as_str(), "login" | "register" | "form" | "detail")))
        .unwrap_or(&spec.screens[0]);
    routes.push_str(&format!("\n    /** First screen. */\n    const val Start = {}\n    /** Main screen after signing in. */\n    const val Home = {}\n", spec.start_screen, home.id));
    let bottom = spec.bottom_nav();
    let bottom_items: String = bottom.iter().map(|s| format!("    BottomItem(Routes.{}, {}, Icons.Filled.{}),\n", s.id, kt_string(&s.title), s.icon)).collect();
    let mut dests = String::new();
    for s in &spec.screens {
        dests.push_str(&format!(
            "            composable(\n                route = \"${{Routes.{id}}}?itemId={{itemId}}\",\n                arguments = listOf(navArgument(\"itemId\") {{ type = NavType.LongType; defaultValue = -1L }}),\n            ) {{ entry ->\n                {id}Screen(nav, entry.arguments?.getLong(\"itemId\") ?: -1L)\n            }}\n",
            id = s.id));
    }
    let nav_style = if bottom.is_empty() || spec.design.navigation == "none" { "none" } else { spec.design.navigation.as_str() };
    fill(NAVIGATION_KT, &[("PKG", pkg), ("ROUTES", &routes), ("BOTTOM", &bottom_items), ("DESTS", &dests), ("NAVSTYLE", nav_style)])
}

const NAVIGATION_KT: &str = include_str!("kt/Navigation.kt");

fn color_kt(spec: &AppSpec) -> String {
    let (light, dark) = crate::android::colors::schemes_with_background(&spec.primary_color, &spec.secondary_color, &spec.design.style, spec.background_color.as_deref());
    let block = |name: &str, s: &crate::android::colors::Scheme, f: &str| {
        let mut o = format!("val {name} = {f}(\n");
        for (k, c) in &s.entries {
            o.push_str(&format!("    {k} = {},\n", c.kt()));
        }
        o.push_str(")\n");
        o
    };
    format!(
        "package {}.ui.theme\n\nimport androidx.compose.material3.darkColorScheme\nimport androidx.compose.material3.lightColorScheme\nimport androidx.compose.ui.graphics.Color\n\n// Generated from primary {} and secondary {} ({} style).\n{}\n{}",
        spec.package, spec.primary_color, spec.secondary_color, spec.design.style,
        block("LightColors", &light, "lightColorScheme"), block("DarkColors", &dark, "darkColorScheme"))
}

fn tokens_kt(spec: &AppSpec) -> String {
    let d = &spec.design;
    format!(r#"package {pkg}.ui.theme

import androidx.compose.ui.unit.dp

/** Design tokens ({style} style). Use these instead of hard-coded sizes so the whole app stays consistent. */
object AppTokens {{
    const val Style = "{style}"
    val CornerRadius = {radius}.dp
    val Spacing = {spacing}.dp
    val SpacingSmall = {small}.dp
    val SpacingLarge = {large}.dp
    val CardElevation = {elev}.dp
    val ButtonHeight = {bh}.dp
    val BorderWidth = {bw}.dp
    /** filled, tonal or outlined */
    const val ButtonStyle = "{bs}"
    /** elevated, outlined, filled, glass or soft */
    const val CardStyle = "{cs}"
    const val SurfaceAlpha = {alpha}f
    const val GradientBackground = {grad}
    const val LargeTitles = {large_titles}
}}
"#, pkg = spec.package, style = d.style, radius = d.corner_radius, spacing = d.spacing, small = (d.spacing / 2).max(4),
        large = d.spacing * 3 / 2, elev = d.card_elevation, bh = d.button_height, bw = d.border_width, bs = d.button_style,
        cs = d.card_style, alpha = d.surface_alpha, grad = d.gradient_background, large_titles = d.style == "ios")
}

fn type_kt(spec: &AppSpec) -> String {
    let d = &spec.design;
    let family = match d.font_family.as_str() { "serif" => "FontFamily.Serif", "mono" => "FontFamily.Monospace", _ => "FontFamily.SansSerif" };
    let s = |x: f32| format!("{:.1}", x * d.font_scale);
    format!(r#"package {pkg}.ui.theme

import androidx.compose.material3.Typography
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.sp

private val family = {family}
private val titleWeight = FontWeight({w})

val AppTypography = Typography(
    displaySmall = TextStyle(fontFamily = family, fontWeight = titleWeight, fontSize = {a}.sp, lineHeight = {a2}.sp),
    headlineMedium = TextStyle(fontFamily = family, fontWeight = titleWeight, fontSize = {b}.sp, lineHeight = {b2}.sp),
    headlineSmall = TextStyle(fontFamily = family, fontWeight = titleWeight, fontSize = {c}.sp, lineHeight = {c2}.sp),
    titleLarge = TextStyle(fontFamily = family, fontWeight = titleWeight, fontSize = {d}.sp, lineHeight = {d2}.sp),
    titleMedium = TextStyle(fontFamily = family, fontWeight = FontWeight.Medium, fontSize = {e}.sp, lineHeight = {e2}.sp),
    bodyLarge = TextStyle(fontFamily = family, fontWeight = FontWeight.Normal, fontSize = {f}.sp, lineHeight = {f2}.sp),
    bodyMedium = TextStyle(fontFamily = family, fontWeight = FontWeight.Normal, fontSize = {g}.sp, lineHeight = {g2}.sp),
    labelLarge = TextStyle(fontFamily = family, fontWeight = FontWeight.Medium, fontSize = {h}.sp, lineHeight = {h2}.sp),
)
"#, pkg = spec.package, family = family, w = d.title_weight, a = s(36.0), a2 = s(44.0), b = s(28.0), b2 = s(36.0), c = s(24.0), c2 = s(32.0),
        d = s(22.0), d2 = s(28.0), e = s(16.0), e2 = s(24.0), f = s(16.0), f2 = s(24.0), g = s(14.0), g2 = s(20.0), h = s(14.0), h2 = s(20.0))
}

const THEME_KT: &str = include_str!("kt/Theme.kt");

const COMPONENTS_KT: &str = include_str!("kt/Components.kt");

const FORMATTERS_KT: &str = include_str!("kt/Formatters.kt");

/// Instrumented test: data written by a repository must still be there for a new repository instance
/// (exactly what happens when the app is closed and opened again). Runs on a device/emulator.
/// MVVM: one ViewModel per entity. Screens get it with `viewModel()` and never touch the repository directly.
/// List state (search, filters, sort) lives in the ViewModel, so it survives rotation.
fn view_model(spec: &AppSpec, e: &Entity) -> String {
    let pkg = &spec.package;
    let repo = repo_property(&e.name);
    format!(r#"package {pkg}.ui.viewmodel

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import {pkg}.data.AppData
import {pkg}.data.model.{e}
import kotlinx.coroutines.flow.StateFlow

/**
 * ViewModel for {e} screens (MVVM). Screens read [items] and call the actions below; the data itself is kept
 * by the repository. Get it in a screen with `val vm: {e}ViewModel = viewModel()`.
 */
class {e}ViewModel : ViewModel() {{
    private val repository = AppData.{repo}

    val items: StateFlow<List<{e}>> = repository.items

    /** Screen state that survives rotation. */
    var query by mutableStateOf("")
    var filter by mutableStateOf("All")
    var choice by mutableStateOf("All")
    var sort by mutableStateOf("Newest")

    fun all(): List<{e}> = repository.all()
    fun get(id: Long): {e}? = repository.get(id)
    fun add(item: {e}): {e} = repository.add(item)
    fun update(item: {e}) = repository.update(item)
    fun upsert(item: {e}): {e} = repository.upsert(item)
    fun delete(id: Long) = repository.delete(id)
}}
"#, e = e.name)
}

/// A real UI test: starts the app, and opens every main screen through the configured navigation
/// (bottom bar, drawer, tabs or rail), checking that it becomes the selected one.
fn ui_test(spec: &AppSpec) -> String {
    let pkg = &spec.package;
    let t = &spec.tech;
    let lock = t.app_lock != "none";
    let main = spec.bottom_nav();
    let starts_on_main = main.iter().any(|s| s.id == spec.start_screen) && spec.design.navigation != "none";
    let labels: Vec<String> = if starts_on_main { main.iter().map(|s| kt_string(&s.title)).collect() } else { vec![] };
    let mut extra = String::new();
    if t.block_screenshots {
        extra.push_str(r#"
    @Test
    fun screenshotsAreBlocked() {
        unlockIfNeeded()
        val flags = rule.activity.window.attributes.flags
        assertTrue("FLAG_SECURE must be set", flags and WindowManager.LayoutParams.FLAG_SECURE != 0)
    }
"#);
    }
    if t.hardened {
        extra.push_str(r#"
    @Test
    fun tapsAreIgnoredWhileObscured() {
        unlockIfNeeded()
        assertTrue(rule.activity.window.decorView.filterTouchesWhenObscured)
    }
"#);
    }
    if lock {
        extra.push_str(r#"
    @Test
    fun appLocksWhenItLeavesTheScreen() {
        unlockIfNeeded()
        rule.activityRule.scenario.moveToState(Lifecycle.State.CREATED)
        rule.activityRule.scenario.moveToState(Lifecycle.State.RESUMED)
        rule.waitForIdle()
        rule.onNodeWithTag("pin_field").assertExists()
        unlockIfNeeded()
    }

    @Test
    fun wrongPinDoesNotUnlock() {
        unlockIfNeeded()
        rule.runOnUiThread { AppLock.lock() }
        rule.waitForIdle()
        rule.onNodeWithTag("pin_field").performTextInput("000000")
        rule.onNodeWithTag("pin_submit").performClick()
        rule.waitUntil(15_000) { rule.onAllNodesWithText("Wrong PIN", substring = true).fetchSemanticsNodes().isNotEmpty() }
        rule.onNodeWithTag("pin_field").assertExists()
        unlockIfNeeded()
    }
"#);
        if t.duress_pin {
            if let Some(e) = spec.entities.first() {
                let args: Vec<String> = e.fields.iter().filter(|f| f.ty == "String").map(|f| format!("{} = \"duress-test\"", f.name)).collect();
                extra.push_str(&format!(r#"
    @Test
    fun duressPinErasesEverything() {{
        unlockIfNeeded()
        assertTrue(AppLock.setDuressPin(DURESS))
        AppData.{repo}.add({e}({args}))
        assertTrue(AppData.{repo}.all().isNotEmpty())
        rule.runOnUiThread {{ AppLock.lock() }}
        rule.waitForIdle()
        enterPin(DURESS)
        rule.waitUntil(15_000) {{ rule.onAllNodesWithTag("pin_field").fetchSemanticsNodes().isEmpty() }}
        assertTrue("the duress PIN must erase all data", AppData.{repo}.all().isEmpty())
        AppLock.setDuressPin(null)
    }}
"#, repo = repo_property(&e.name), e = e.name, args = args.join(", ")));
            }
        }
    }
    let lock_imports = if lock {
        format!("import androidx.compose.ui.test.onAllNodesWithTag\nimport androidx.compose.ui.test.onAllNodesWithText\nimport androidx.compose.ui.test.onNodeWithTag\nimport androidx.compose.ui.test.performTextInput\nimport androidx.lifecycle.Lifecycle\nimport {pkg}.data.AppData\nimport {pkg}.data.model.*\nimport {pkg}.security.AppLock\n")
    } else { String::new() };
    let unlock = if lock {
        r#"
    /** The test's own PIN; the app is set up with it on the first start. */
    private val PIN = "246813"
    private val DURESS = "975310"

    private fun enterPin(pin: String) {
        rule.onNodeWithTag("pin_field").performTextInput(pin)
        rule.onNodeWithTag("pin_submit").performClick()
        rule.waitForIdle()
    }

    /** Sets up the PIN on the first start, or unlocks with it. */
    private fun unlockIfNeeded() {
        rule.waitForIdle()
        if (rule.onAllNodesWithText("Choose a PIN").fetchSemanticsNodes().isNotEmpty()) {
            enterPin(PIN)
            enterPin(PIN)
        } else if (rule.onAllNodesWithTag("pin_field").fetchSemanticsNodes().isNotEmpty()) {
            enterPin(PIN)
        }
        rule.waitUntil(15_000) { rule.onAllNodesWithTag("pin_field").fetchSemanticsNodes().isEmpty() }
    }
"#.to_string()
    } else {
        "\n    private fun unlockIfNeeded() {}\n".to_string()
    };
    format!(r#"package {pkg}

import android.view.WindowManager
import androidx.compose.ui.test.hasClickAction
import androidx.compose.ui.test.hasText
import androidx.compose.ui.test.isSelected
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onFirst
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performClick
import androidx.test.ext.junit.runners.AndroidJUnit4
{lock_imports}import {pkg}.navigation.NAV_STYLE
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** Generated by Local Android Studio: the app starts, every main screen can be opened, and the security settings work. */
@RunWith(AndroidJUnit4::class)
class AppUiTest {{
    @get:Rule
    val rule = createAndroidComposeRule<MainActivity>()

    /** Main screens in the navigation ({nav}); empty when the app starts on a sign-in screen. */
    private val mainScreens = listOf<String>({labels})
{unlock}
    @Test
    fun appStarts() {{
        unlockIfNeeded()
        rule.onRoot().assertExists()
    }}

    @Test
    fun everyMainScreenCanBeOpened() {{
        unlockIfNeeded()
        for (label in mainScreens) {{
            openMenuIfDrawer()
            rule.onAllNodes(hasText(label) and hasClickAction()).onFirst().performClick()
            rule.waitForIdle()
            openMenuIfDrawer()
            rule.onAllNodes(hasText(label) and isSelected()).onFirst().assertExists()
            if (NAV_STYLE == "drawer") {{
                rule.onAllNodes(hasText(label) and hasClickAction()).onFirst().performClick()
                rule.waitForIdle()
            }}
        }}
    }}
{extra}
    private fun openMenuIfDrawer() {{
        if (NAV_STYLE == "drawer") {{
            rule.onNodeWithContentDescription("Menu").performClick()
            rule.waitForIdle()
        }}
    }}
}}
"#, nav = spec.design.navigation, labels = labels.join(", "))
}

/// Instrumented tests that assert the simple games actually behave correctly — not merely that they
/// launch. Returns None when the app has no game screen. One test per game kind (the first of each).
fn game_behavior_test(spec: &AppSpec) -> Option<String> {
    let mut tests = String::new();
    let mut seen: Vec<&str> = Vec::new();
    for sc in &spec.screens {
        let kind = sc.kind.as_str();
        if !matches!(kind, "tictactoe" | "guess" | "rps") || seen.contains(&kind) {
            continue;
        }
        seen.push(kind);
        let title = kt_string(&sc.title);
        match kind {
            "tictactoe" => tests.push_str(&format!(r#"
    @Test
    fun ticTacToeDetectsAWin() {{
        goTo({title})
        // X plays the top row (cells 0, 1, 2); O answers in the middle row (cells 3, 4).
        for (tag in listOf("cell0", "cell3", "cell1", "cell4", "cell2")) {{
            rule.onNodeWithTag(tag).performClick()
            rule.waitForIdle()
        }}
        rule.waitUntil(5_000) {{ rule.onAllNodesWithText("X wins", substring = true).fetchSemanticsNodes().isNotEmpty() }}
        rule.onNodeWithText("X wins", substring = true).assertExists()
    }}
"#)),
            "guess" => tests.push_str(&format!(r#"
    @Test
    fun guessCountsTriesAndResets() {{
        goTo({title})
        rule.onNodeWithTag("guess_entry").performTextInput("50")
        rule.onNodeWithText("Check").performClick()
        rule.waitForIdle()
        rule.onNodeWithText("Tries: 1").assertExists()
        rule.onNodeWithText("New game").performClick()
        rule.waitForIdle()
        rule.onNodeWithText("Tries: 0").assertExists()
    }}
"#)),
            "rps" => tests.push_str(&format!(r#"
    @Test
    fun rockPaperScissorsPlaysAndScores() {{
        goTo({title})
        rule.onNodeWithText("Rock").performClick()
        rule.waitForIdle()
        rule.onNodeWithText("You: Rock", substring = true).assertExists()
    }}
"#)),
            _ => {}
        }
    }
    if seen.is_empty() {
        return None;
    }
    // Only import the matchers the generated tests actually use (keeps the file warning-free).
    let mut imports: Vec<&str> = vec![
        "import androidx.compose.ui.test.hasClickAction",
        "import androidx.compose.ui.test.hasText",
        "import androidx.compose.ui.test.junit4.createAndroidComposeRule",
        "import androidx.compose.ui.test.onFirst",
        "import androidx.compose.ui.test.onNodeWithText",
        "import androidx.compose.ui.test.performClick",
    ];
    if seen.contains(&"tictactoe") {
        imports.push("import androidx.compose.ui.test.onAllNodesWithText");
    }
    if seen.contains(&"tictactoe") || seen.contains(&"guess") {
        imports.push("import androidx.compose.ui.test.onNodeWithTag");
    }
    if seen.contains(&"guess") {
        imports.push("import androidx.compose.ui.test.performTextInput");
    }
    imports.sort_unstable();
    let imports = imports.join("\n");
    let pkg = &spec.package;
    Some(format!(r#"package {pkg}

{imports}
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

/** Generated by Local Android Studio: the games play correctly, not just launch without crashing. */
@RunWith(AndroidJUnit4::class)
class GameBehaviorTest {{
    @get:Rule
    val rule = createAndroidComposeRule<MainActivity>()

    /** Opens the screen by its navigation label when there is a navigation bar; a no-op otherwise. */
    private fun goTo(title: String) {{
        rule.waitForIdle()
        val nav = rule.onAllNodes(hasText(title) and hasClickAction())
        if (nav.fetchSemanticsNodes().isNotEmpty()) {{
            nav.onFirst().performClick()
            rule.waitForIdle()
        }}
    }}
{tests}}}
"#))
}

fn persistence_test(spec: &AppSpec) -> String {
    let pkg = &spec.package;
    let mut tests = String::new();
    let mut imports = String::new();
    for e in &spec.entities {
        imports.push_str(&format!("import {pkg}.data.{0}Repository\nimport {pkg}.data.model.{0}\n", e.name));
        let args: Vec<String> = e.fields.iter().filter(|f| f.ty == "String").map(|f| format!("{} = \"persist-test\"", f.name)).collect();
        if spec.tech.storage == "none" {
            // configuration "no database": prove that nothing is written to the phone
            tests.push_str(&format!(r#"
    @Test
    fun {lower}IsNotStored() {{
        val first = {e}Repository(context)
        val saved = first.add({e}({args}))
        first.awaitWrites()
        assertNull({e}Repository(context).get(saved.id))
    }}
"#, lower = crate::android::spec::lower_camel(&e.name), e = e.name, args = args.join(", ")));
            continue;
        }
        if crate::android::techconfig::retention_days(&spec.tech) > 0 {
            let days = crate::android::techconfig::retention_days(&spec.tech);
            tests.push_str(&format!(r#"
    @Test
    fun {lower}OldItemsAreDeleted() {{
        val repo = {e}Repository(context)
        repo.clear()
        val old = System.currentTimeMillis() - ({days}L + 1L) * 24L * 60L * 60L * 1000L
        repo.add({e}({args}, createdAt = old))
        repo.awaitWrites()
        assertTrue("items older than {days} days must be removed on reopen", {e}Repository(context).all().isEmpty())
    }}
"#, lower = crate::android::spec::lower_camel(&e.name), e = e.name, args = args.join(", "), days = days));
        }
        tests.push_str(&format!(r#"
    @Test
    fun {lower}SurvivesRestart() {{
        val first = {e}Repository(context)
        first.clear()
        val saved = first.add({e}({args}))
        first.awaitWrites()
{raw}        val reopened = {e}Repository(context)
        assertEquals(saved, reopened.get(saved.id))
        reopened.delete(saved.id)
        reopened.awaitWrites()
        assertNull({e}Repository(context).get(saved.id))
    }}
"#, lower = crate::android::spec::lower_camel(&e.name), e = e.name, args = args.join(", "),
            raw = if spec.tech.encrypt_data {
                format!("        // encrypted storage: the file on the phone must not contain the saved text\n        val raw = java.io.File(context.filesDir, \"{}.json\").readBytes()\n        assertTrue(String(raw, 0, 4, Charsets.US_ASCII) == \"LAS1\")\n        assertFalse(String(raw, Charsets.ISO_8859_1).contains(\"persist-test\"))\n", lower_camel(&e.name))
            } else { String::new() }));
    }
    format!(r#"package {pkg}

import android.content.Context
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import {pkg}.data.AppSettings
{imports}import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith

/** Generated by Local Android Studio: proves that data is still there after the app is restarted. */
@RunWith(AndroidJUnit4::class)
class PersistenceTest {{
    private val context: Context = ApplicationProvider.getApplicationContext()

    @Test
    fun settingsSurviveRestart() {{
        AppSettings(context).setThemeMode("dark")
        assertEquals("dark", AppSettings(context).themeMode.value)
        AppSettings(context).setThemeMode("system")
    }}
{tests}}}
"#)
}

const FORMATTERS_TEST: &str = r#"package {{PKG}}

import {{PKG}}.util.Formatters
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class FormattersTest {
    @Test
    fun wholeNumbersHaveNoDecimals() {
        assertEquals("12", Formatters.number(12.0))
    }

    @Test
    fun lastDaysAreOrderedOldestFirst() {
        val days = Formatters.lastDays(7)
        assertEquals(7, days.size)
        assertTrue(days.zipWithNext().all { (a, b) -> a < b })
    }

    @Test
    fun todayIsToday() {
        assertTrue(Formatters.isToday(System.currentTimeMillis()))
    }
}
"#;

fn project_readme(spec: &AppSpec) -> String {
    let screens: String = spec.screens.iter().map(|s| format!("- **{}** (`{}Screen.kt`, {}): {}\n", s.title, s.id, s.kind, s.description)).collect();
    let feats: String = spec.features.iter().map(|f| format!("- {}: {}\n", f.name, f.description)).collect();
    let verify = if spec.tech.privacy_report {
        "\n## Verify this build\n\nThis project builds reproducibly: building the same source again produces the same APK (apart from the\nsignature). After a build, `SBOM.md` lists every component and the APK's SHA-256. Check a downloaded APK with:\n\n```bash\nsha256sum app/build/outputs/apk/debug/*.apk\n```\n\nSee `PRIVACY.md` for what the app stores and what it cannot do.\n"
    } else { "" };
    format!("# {}\n\n{}\n\nGenerated by Local Android Studio. Free and open source.\n\n## Features\n{}\n## Screens\n{}\n## Build\n\n```bash\n./gradlew assembleDebug\n```\n\nThe APK is written to `app/build/outputs/apk/debug/`. For a release build:\n\n```bash\n./gradlew assembleRelease\n```\n{}\n## Architecture\n{}\n\n## Licence\n\nMIT — see `LICENSE`.\n",
        spec.name, spec.description, feats, screens, verify, spec.architecture)
}

/// F-Droid full description: what the app does and its privacy properties, in plain text.
fn full_description(spec: &AppSpec) -> String {
    let mut o = String::new();
    o.push_str(if spec.description.is_empty() { &spec.name } else { &spec.description });
    o.push_str("\n\n");
    if !spec.features.is_empty() {
        o.push_str("Features:\n");
        for f in &spec.features { o.push_str(&format!("* {}\n", f.name)); }
        o.push('\n');
    }
    for line in crate::android::generic::privacy_lines(spec) { o.push_str(&format!("* {line}\n")); }
    o.push_str("\nBuilt with Local Android Studio. Free and open source.\n");
    o
}

/// A permissive MIT licence so the generated app is clearly reusable FOSS.
fn mit_license(spec: &AppSpec) -> String {
    let year = chrono::Local::now().format("%Y");
    format!("MIT License\n\nCopyright (c) {year} {}\n\nPermission is hereby granted, free of charge, to any person obtaining a copy\nof this software and associated documentation files (the \"Software\"), to deal\nin the Software without restriction, including without limitation the rights\nto use, copy, modify, merge, publish, distribute, sublicense, and/or sell\ncopies of the Software, and to permit persons to whom the Software is\nfurnished to do so, subject to the following conditions:\n\nThe above copyright notice and this permission notice shall be included in all\ncopies or substantial portions of the Software.\n\nTHE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR\nIMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,\nFITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE\nAUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER\nLIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,\nOUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE\nSOFTWARE.\n", spec.name)
}

/// A compact description of the generated API, given to the AI so it writes code that fits.
pub fn contract(spec: &AppSpec) -> String {
    let pkg = &spec.package;
    let mut c = format!("Package: {pkg}\nEvery screen is a file {pkg}.ui.screens.<Id>Screen with exactly this signature:\n  @Composable fun <Id>Screen(nav: AppNavigator, itemId: Long = -1L)\n\n");
    c.push_str("NAVIGATION (package navigation):\n  Routes constants: ");
    c.push_str(&spec.screens.iter().map(|s| format!("Routes.{}", s.id)).collect::<Vec<_>>().join(", "));
    c.push_str(", Routes.Home\n  nav.open(Routes.X)            // open a screen\n  nav.open(Routes.X, item.id)   // open a screen for an item (it receives itemId)\n  nav.openTop(Routes.X)         // switch tab\n  nav.replaceAll(Routes.X)      // clear back stack (after login/logout)\n  nav.back()\n\n");
    // Configuration chosen in the App Configuration Studio. These are rules, checked after generation.
    c.push_str(&format!("CONFIGURATION (chosen by the user — you MUST follow it): {}\n", crate::android::techconfig::describe(&spec.tech)));
    c.push_str("  Kotlin + Jetpack Compose only (no XML layouts, no Java).\n");
    if spec.tech.architecture == "mvvm" {
        c.push_str("  Architecture MVVM: in every list, form and detail screen of an entity get its ViewModel with\n    val vm: <Entity>ViewModel = viewModel()\n  and use vm.items / vm.get / vm.add / vm.update / vm.upsert / vm.delete instead of AppData.<name>.\n  List state lives in the ViewModel: var query by vm::query, var filter by vm::filter, var choice by vm::choice, var sort by vm::sort.\n  Never call AppData.<name> of that entity in those screens.\n");
    } else {
        c.push_str("  Architecture simple: screens use the repositories in AppData directly. Do not create ViewModels.\n");
    }
    if spec.tech.storage == "none" {
        c.push_str("  Storage: none — data is kept in memory only. Do not write files or databases, and do not tell the user data is saved.\n");
    } else {
        c.push_str("  Storage: local JSON files through the repositories below. Do not add Room, SQLite or other storage.\n");
    }
    if !spec.tech.dark_mode {
        c.push_str("  Dark mode is off: do not offer a theme switch.\n");
    }
    c.push_str("  The main navigation (bottom bar, drawer, tabs or rail) is provided by the app frame: never draw your own navigation bar, drawer or tab row.\n");
    c.push_str("  Security & privacy (always): store data ONLY through the repositories (never files, SharedPreferences or MediaStore yourself); never write to the log (no Log.d/println); no analytics, ads or tracking.\n");
    if spec.tech.no_network { c.push_str("  No internet access: never use network code (URL, HttpURLConnection, sockets, WebView).\n"); }
    if spec.tech.wipe_button { c.push_str("  The settings screen must keep the \"Erase all data\" button that calls AppData.eraseAll() and then nav.replaceAll(Routes.Start).\n"); }
    if spec.tech.privacy_report { c.push_str("  The settings screen must keep its \"Privacy\" section.\n"); }
    if spec.tech.app_lock != "none" { c.push_str(&format!("  App lock: never touch {}.security.AppLock (no unlocking, resetting or PIN changes in screens); the settings screen must keep its \"App lock\" section with LockSettings().\n", spec.package)); }
    c.push_str("  Never change window flags (FLAG_SECURE) or touch filtering; MainActivity handles security.\n");
    c.push('\n');
    c.push_str(if spec.tech.storage == "none" { "DATA (package data, kept in memory while the app runs):\n" } else { "DATA (package data, everything persists on the device):\n" });
    for e in &spec.entities {
        let fields: Vec<String> = e.fields.iter().map(|f| match f.ty.as_str() {
            "Choice" => format!("{}: String /* one of {} */", f.name, f.options.iter().map(|o| kt_string(o)).collect::<Vec<_>>().join(", ")),
            "Relation" => format!("{}: Long /* id of a {} (0 = none) */", f.name, f.target.clone().unwrap_or_default()),
            _ => format!("{}: {}", f.name, kt_type(f)),
        }).collect();
        c.push_str(&format!("  data class {}(val id: Long = 0L, {}, val createdAt: Long)   // Date fields are epoch millis (Long)\n", e.name, fields.join(", ")));
        c.push_str(&format!("  AppData.{p}: {e}Repository with: items: StateFlow<List<{e}>>, all(), get(id: Long): {e}?, add(item): {e}, update(item), upsert(item), delete(id: Long), clear()\n",
            p = repo_property(&e.name), e = e.name));
        c.push_str(&format!("    usage: val {p} by AppData.{p}.items.collectAsState()\n", p = repo_property(&e.name)));
    }
    c.push_str("  AppData.eraseAll()   // deletes all data, settings and the encryption key
  AppData.settings: themeMode: StateFlow<String> (\"system\"|\"light\"|\"dark\"), setThemeMode(m), notifications: StateFlow<Boolean>, setNotifications(b), getString(key), putString(key, value)\n");
    if spec.has_auth() {
        c.push_str("  AppData.auth: currentUser: StateFlow<String?>, displayName(): String, register(name, email, password): String? (null = ok, else error message), login(email, password): String?, logout()\n");
    }
    c.push_str("\nUI COMPONENTS (package ui.components) — use them for a consistent design:\n");
    c.push_str("  AppScreen(title: String, nav: AppNavigator, showBack: Boolean = false, actions: @Composable RowScope.() -> Unit = {}, floatingActionButton: @Composable () -> Unit = {}) { padding -> ... }   // ALWAYS apply Modifier.padding(padding) to the content\n");
    c.push_str("  AppCard(modifier, onClick: (() -> Unit)? = null) { column content }\n  AppButton(text, onClick, modifier, icon: ImageVector? = null, enabled = true)\n  SectionHeader(text)\n  EmptyState(title, message, icon: ImageVector)\n  StatCard(label: String, value: String, modifier, icon: ImageVector? = null)\n  SimpleBarChart(values: List<Float>, labels: List<String>, modifier)\n  ProgressRow(label: String, progress: Float)\n  SearchField(value, onValueChange, placeholder)\n  NumberField(value: String, onValueChange: (String) -> Unit, label: String, decimal: Boolean = false)\n  ConfirmDialog(title, text, confirmLabel = \"Delete\", onConfirm, onDismiss)\n  ChoiceChips(label, options: List<String>, selected: String, onSelect: (String) -> Unit)   // for Choice fields\n  PickerField(label, options: List<Pair<Long, String>>, selected: Long, onSelect: (Long) -> Unit)   // for Relation fields (0 = none)\n  SortMenu(options: List<String>, selected: String, onSelect: (String) -> Unit)\n  pickDate(context, initialMillis) { millis -> ... }   // date picker; get context with LocalContext.current\n");
    c.push_str("THEME (package ui.theme): AppTokens.Spacing, AppTokens.SpacingSmall, AppTokens.SpacingLarge, AppTokens.CornerRadius (Dp); MaterialTheme.colorScheme / typography; isAppInDarkTheme()\n");
    c.push_str("UTIL (package util): Formatters.date(millis), dateTime(millis), shortDay(millis), number(double), money(double), startOfDay(millis), isToday(millis), lastDays(n): List<Long>\n");
    c.push_str(&format!("ICONS: only Icons.Filled.<Name> with Name one of: {}\n", crate::android::icons::CORE_ICONS.join(", ")));
    c
}

#[cfg(test)]
pub mod tests_support {
    use crate::android::spec::{normalize, AppSpec, UserConfig};
    use serde_json::json;

    pub fn sample() -> AppSpec {
        normalize(&json!({
            "name": "Todo Pro", "package": "com.example.todopro",
            "entities": [{"name": "Task", "fields": [{"name": "title", "type": "String", "required": true}, {"name": "done", "type": "Boolean"},
                {"name": "due", "type": "Date"}, {"name": "priority", "type": "Int"}, {"name": "cost", "type": "Double"}]}],
            "screens": [{"id": "Dashboard", "kind": "dashboard", "in_bottom_nav": true}, {"id": "Tasks", "kind": "list", "entity": "Task", "in_bottom_nav": true},
                {"id": "TaskEdit", "kind": "form", "entity": "Task"}, {"id": "Stats", "kind": "stats", "in_bottom_nav": true},
                {"id": "Settings", "kind": "settings", "in_bottom_nav": true}, {"id": "About", "kind": "custom"}]
        }), &UserConfig::default(), "todo").0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_templates_get_behavior_tests() {
        for (id, method, probe) in [
            ("tictactoe", "ticTacToeDetectsAWin", "\"cell0\""),
            ("guess", "guessCountsTriesAndResets", "guess_entry"),
            ("rps", "rockPaperScissorsPlaysAndScores", "You: Rock"),
        ] {
            let spec = crate::android::templates::spec(id, "", &format!("com.example.{id}")).unwrap();
            let g = generate(&spec);
            let test = g.files.iter().find(|(n, _)| n.ends_with("GameBehaviorTest.kt"))
                .unwrap_or_else(|| panic!("{id}: no GameBehaviorTest.kt"));
            assert!(test.1.contains(method), "{id}: missing @Test {method}");
            assert!(test.1.contains(probe), "{id}: missing probe {probe}");
            assert!(test.1.contains("createAndroidComposeRule<MainActivity>()"), "{id}: no compose rule");
        }
        // a plain data app has no game behavior test
        let todo = crate::android::templates::spec("todo", "", "com.example.todo").unwrap();
        assert!(!generate(&todo).files.iter().any(|(n, _)| n.ends_with("GameBehaviorTest.kt")));
    }

    #[test]
    fn generates_expected_files() {
        let spec = tests_support::sample();
        let g = generate(&spec);
        let names: Vec<&str> = g.files.iter().map(|(n, _)| n.as_str()).collect();
        for want in ["settings.gradle.kts", "build.gradle.kts", "app/build.gradle.kts", "app/src/main/AndroidManifest.xml",
            "app/src/main/java/com/example/todopro/MainActivity.kt", "app/src/main/java/com/example/todopro/data/TaskRepository.kt",
            "app/src/main/java/com/example/todopro/navigation/Navigation.kt", "app/src/main/java/com/example/todopro/ui/theme/Theme.kt"] {
            assert!(names.contains(&want), "missing {want}");
        }
        let nav = &g.files.iter().find(|(n, _)| n.ends_with("Navigation.kt")).unwrap().1;
        assert!(nav.contains("const val TaskEdit = \"TaskEdit\""));
        assert!(nav.contains("TaskEditScreen(nav,"));
        let gradle = &g.files.iter().find(|(n, _)| n == "app/build.gradle.kts").unwrap().1;
        assert!(gradle.contains("applicationId = \"com.example.todopro\""));
        assert!(gradle.contains("/META-INF/{AL2.0,LGPL2.1}"));
        let model = &g.files.iter().find(|(n, _)| n.ends_with("model/Task.kt")).unwrap().1;
        assert!(model.contains("val due: Long = System.currentTimeMillis()"));
        // no unfilled placeholders anywhere, and no Rust syntax leaking into Kotlin
        for (n, c) in &g.files {
            assert!(!c.contains("{{"), "placeholder left in {n}");
            if n.ends_with(".kt") {
                assert!(!c.lines().any(|l| l.trim_start().starts_with("fn ") || l.contains(" fn ")), "Rust 'fn' in Kotlin file {n}");
            }
        }
        let test = &g.files.iter().find(|(n, _)| n.ends_with("PersistenceTest.kt")).unwrap().1;
        assert!(test.contains("fun taskSurvivesRestart()"));
        for want in ["fastlane/metadata/android/en-US/title.txt", "fastlane/metadata/android/en-US/full_description.txt", "LICENSE", "app/proguard-rules.pro"] {
            assert!(names.contains(&want), "missing {want}");
        }
    }

    #[test]
    fn choices_relations_and_sorting_in_generated_code() {
        let t = crate::android::templates::spec("productivity", "", "").unwrap();
        let g = generate(&t);
        let file = |suffix: &str| g.files.iter().find(|(n, _)| n.ends_with(suffix)).unwrap_or_else(|| panic!("{suffix}")).1.clone();
        assert!(file("model/TimeEntry.kt").contains("val projectId: Long = 0L"));
        assert!(file("ui/components/Components.kt").contains("fun PickerField("));
        let screen = |id: &str| crate::android::generic::baseline_screen(&t, t.screens.iter().find(|s| s.id == id).unwrap());
        assert!(screen("Time").contains("SortMenu(options = listOf(\"Newest\", \"Oldest\""));
        assert!(screen("TimeEntryEdit").contains("PickerField(label = \"Project *\""));
        assert!(screen("TimeEntryEdit").contains("projectId == 0L -> error"));
        assert!(screen("ProjectDetail").contains("it.projectId == item.id"));
        assert!(screen("Reports").contains("By project"));
        let c = crate::android::templates::spec("finance", "", "").unwrap();
        let g2 = generate(&c);
        let m = g2.files.iter().find(|(n, _)| n.ends_with("model/Expense.kt")).unwrap().1.clone();
        assert!(m.contains("val category: String = \"Groceries\""), "{m}");
    }

    #[test]
    fn escapes() {
        assert_eq!(kt_string("a\"$b"), "\"a\\\"\\$b\"");
        assert_eq!(xml_escape("Tom's & <b>"), "Tom\\'s &amp; &lt;b&gt;");
    }
}
