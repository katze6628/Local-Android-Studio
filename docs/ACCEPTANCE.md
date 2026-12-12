# Acceptance tests — status

This file records what has actually been executed, where, and what has not. Nothing is marked as passed unless it ran.
Last update: 2026-12-12 (version 0.3.0, security & privacy update).

| Test | Status | Evidence / limitation |
|---|---|---|
| **A** Debian installation | ✅ **Passed on Debian 13 (trixie), x86_64** | Reported by the owner on 2026-12-12: `./install.sh` followed by `./setup-check.sh` — all required checks passed: binary, shared libraries, terminal command, menu entry, desktop window starts, OpenJDK 21, Android SDK (platform android-35, build-tools 35.0.0, apksigner, ADB, licences), Gradle Wrapper 8.11.1, Ollama API with an installed model, folders. Emulator not installed (optional). |
| **B** Local AI | ⚠️ **Executed against a mock Ollama**, not a real model | In the running desktop app (Xvfb): Ollama detected, version shown, installed model listed, model selected as active, connection test, spec generation streamed. Real-model run: `ai-e2e` workflow (manual, see below). |
| **C** Complete Android generation | ✅ **Passed with a real local model** (reported by the owner, 2026-12-12) | The owner generated a to-do app ("Taskly") with a local model on Debian 13; it built into a verified APK. Also covered automatically: the end-to-end pipeline test (mock AI) and real Gradle builds of every template in CI. |
| **D** APK verification | ✅ **Passed in CI and on a real phone** | CI: aapt2 + apksigner for every template. Real device (owner, 2026-12-12): Taskly installed and opened on a Pixel 10a with GrapheneOS, a task was created, the app was closed and reopened, and the task was still there (data persistence). Automated emulator runs: see the CI device job. |
| **E** AI modifications | ⚠️ **Executed with a mock AI** | `tests/pipeline_e2e.rs`: "Change the app's primary color to blue and add a statistics screen." → spec updated, `Color.kt` regenerated with the new blue, `StatisticsScreen.kt` created, navigation updated, change committed to git, project rebuilds at the first attempt. With a real model: part of the `ai-e2e` workflow (not run yet). |
| **F** Delivery | ✅ **Passed in CI** (headless) · GUI save dialog not automated | CI: APK copied to `~/AndroidProjects/Builds/<App>/` with `build-info.json`, `build.log`, `source-project.zip`; package name checked by aapt2; non-empty; valid package; the report's `apk_path` points to the delivered file. The result screen's buttons use exactly that path. |
| **G** Update safety | ⚠️ **Not executed on a real installation** | `update.sh` never touches `~/AndroidProjects`, `~/.config/local-android-studio` or Ollama models, and compares file counts of projects and settings before/after, aborting with an error if anything decreased. To do: run on an installed system with projects. |

## How to run them yourself

```bash
# A
./install.sh && ./setup-check.sh
# B + C + E (desktop): AI Models › choose a model › Test › Use; Create Android App with the Test C prompt;
#   then in the app's workspace ask: "Change the app's primary color to blue and add a statistics screen."
# C + E (headless)
local-android-studio cli generate "Create a simple but beautiful native Android to-do application. …"
local-android-studio cli modify ~/AndroidProjects/<App> "Change the app's primary color to blue and add a statistics screen."
# D
local-android-studio cli validate ~/AndroidProjects/Builds/<App>/<App>-debug.apk <package>
# G
./update.sh
```

On GitHub: **Actions › AI end-to-end › Run workflow** runs Test C, D and E with a real local model on the CI machine
(CPU only — expect one to three hours) and uploads the APKs, reports and logs.

## Upgrade 0.2 — requirement status

| Requirement | Status | Evidence |
|---|---|---|
| 1. Autonomous development | ✅ pipeline complete; ⚠️ not yet run with a real model | End-to-end test with mock AI; all templates build into verified APKs in CI |
| 2. Intelligent self-repair | ✅ implemented and tested | Diagnosis + cause hints, feature guard (unit test: stripped "fix" rejected), restored generated files, repair log — asserted in the end-to-end test |
| 3. Model intelligence | ✅ implemented; ⚠️ benchmark not yet run on a real model | Per-step models; model statistics from real builds (DB test); benchmark runs end-to-end against the mock and stores results |
| 4. Visual preview + natural-language changes | ✅ implemented and tested (mock AI); ⚠️ screenshots not tested on a device | "Make the background dark blue and put the settings button at the top right" → background color in the theme + settings action added (end-to-end test). Device screenshots use `adb screencap`; no device was available |
| 5. Zero programming experience | ✅ implemented | Plain explanations (unit test: no jargon in user text), activity feed, plain failure screens; verified visually in the running app |
| 6. Reliability & testing | ✅ implemented and passing in CI | Navigation, reachability, resources, manifest, crash-pattern and APK-vs-plan checks pass for all 14 real template builds; quality level in every report |

## Version 0.3 — more complex apps and the App Configuration Studio

| Requirement | Status | Evidence |
|---|---|---|
| Apps run on a device, not only compile | ✅ | CI emulator job (API 34): every template is installed, started, driven with 500 random events without crash or ANR (run for commit 28e9120: 14/14 ok) |
| Data survives closing the app | ✅ | Generated instrumented `PersistenceTest` per entity: 14/14 passed on the emulator (commit 28e9120); owner's Pixel 10a test |
| Choice fields, relations, sorting | ✅ | Templates use them (expense category, task priority, recipe category, time entry → project, cart line → product, message → conversation); built with real Gradle and run on the emulator |
| Configuration studio: Beginner/Advanced, pros and cons, compatibility warnings, profiles | ✅ | Checked in the running desktop app (Xvfb): Beginner Mode with reasons, Advanced Mode with pros/cons on every option, "not available yet" options cannot be selected, warning for memory-only storage, built-in profile loaded, own profile saved to SQLite and used again from the CLI |
| Generated project follows the configuration | ✅ (unit level) / CI | Rust test generates every template with five configurations and requires "Project matches the chosen configuration"; CI builds five variants with real Gradle and checks the same report entry (all five passed for commit 14a3e62) |
| Variants run on a device | ✅ | CI run for commit 76e4903: all 14 templates and all 5 configuration variants installed, started and survived 500 random inputs; the generated UI test (every main screen opened via bottom bar, drawer or tabs) and the storage tests passed for every configuration that includes UI tests (17 apps); the 2 variants without UI tests were correctly skipped |
| The AI respects the configuration | ✅ (mock) | Contract states the configuration as rules; violating screens are repaired or replaced (unit test `configuration_violations_are_found_and_stale_files_removed`); not yet run with a real model |

## Security & privacy (v0.3 hardening) — verification

All verified in CI run on the `main` branch (26 apps on an Android 34 emulator, plus APK scans):

| Protection | How it was verified | Result |
|---|---|---|
| Encrypted storage (Keystore AES-256-GCM) | Instrumented test reads the raw file and asserts it is not plaintext | ✅ |
| No internet access | APK permission scan (aapt2) | ✅ |
| No trackers/ads/Play Services | 20 code signatures scanned in every APK's DEX | ✅ |
| No backups | compiled-manifest check (allowBackup=false + extraction rules) | ✅ |
| App lock (PIN / PIN+biometric) | UI test: wrong PIN fails, app re-locks when backgrounded | ✅ |
| Duress PIN erases data | UI test on the Secure Notes template and Maximum Privacy variant | ✅ |
| Erase after wrong PINs | PIN Lock variant built and run | ✅ |
| Block screenshots (FLAG_SECURE) | UI test asserts the flag is set | ✅ |
| Minimal attack surface | UI test (tapjacking filter) + manifest/APK checks | ✅ |
| Automatic clean-up (retention) | Instrumented test: an old item is gone after reopening | ✅ (Retention variant) |
| R8 release: shrink + log stripping | CI builds a signed release, checks mapping.txt and no android.util.Log in the DEX | ✅ |
| Reproducible build | CI builds the same source twice from different folders and compares | ✅ (identical apart from signature) |
| Pinned Gradle distribution checksum | every CI build downloads Gradle and verifies distributionSha256Sum | ✅ |
| SBOM + APK SHA-256 | generated per build, shown on the result screen | ✅ |

The Secure Notes template (PIN+fingerprint, duress, erase-after-wrong-PINs, encrypted) builds and passes on the
emulator, demonstrating the full stack end to end.
