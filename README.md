<p align="center"><img src="app/src-tauri/icons/icon.png" width="112" alt="Local Android Studio"></p>

# Local Android Studio

**Describe an Android app in plain language. Get a real, installable APK — designed, written, compiled,
fixed and verified by AI models that run on your own computer.**

Local Android Studio is an automated Android application factory for Debian Linux:

```
USER PROMPT → AI ANALYSIS → APP DESIGN → CODE GENERATION → ANDROID BUILD → APK VALIDATION → DOWNLOADABLE APK
```

* Native apps: **Kotlin · Jetpack Compose · Material Design 3**, single-activity, Navigation Compose, data stored on the device.
* Not just CRUD: besides list/form data apps, it builds **calculators and converters** (compiled formulas), **counters**, **timers**, **randomizers** (dice/decision) and **simple games** (tic-tac-toe, guess-the-number, rock-paper-scissors).
* **Local AI only**: Ollama, LM Studio or any OpenAI-compatible local server (llama.cpp `llama-server`, vLLM, LocalAI). No cloud API is needed or contacted.
* **Real builds**: the actual Gradle build (`./gradlew assembleDebug`) runs on your machine; compiler errors are analysed and fixed by the AI in targeted rounds.
* **Made for people who can't program**: plain-English progress and explanations ("The navigation of this app contains a mistake. I'm trying to fix it automatically."); technical details only when you ask for them.
* **Honest results**: a generation is only `SUCCESS` when a valid APK exists and passed validation with the Android build tools (`aapt2`, `apksigner`). Nothing is faked, nothing is renamed to `.apk`.
* **Free software**: GPL-3.0-or-later. Everything in the stack is open source, with one unavoidable exception: Google's Android SDK binaries (see [Licences](#licences)).

> Nederlands: Local Android Studio maakt van een beschrijving in gewone taal een echte, installeerbare Android-app (APK),
> met AI die volledig lokaal draait. Installeren: `chmod +x install.sh && ./install.sh`. Zie verder hieronder (Engels).

---

## Contents

1. [Installation](#installation)
2. [First start](#first-start)
3. [Creating an app](#creating-an-app)
   * [App Configuration Studio](#app-configuration-studio)
4. [How generation works](#how-generation-works)
5. [The APK and where it goes](#the-apk-and-where-it-goes)
6. [Changing an app later](#changing-an-app-later)
7. [Design Studio (visual editor)](#design-studio-visual-editor)
8. [Templates](#templates)
9. [Preview, devices and the emulator](#preview-devices-and-the-emulator)
10. [Release signing](#release-signing)
11. [Command line](#command-line)
12. [Paths](#paths)
13. [Updating and uninstalling](#updating-and-uninstalling)
14. [Security](#security)
15. [Testing](#testing)
16. [Architecture](#architecture)
17. [Known limitations](#known-limitations)
18. [Licences](#licences)

---

## Installation

Official targets: **Debian 12 Bookworm, Debian 13 Trixie** (x86_64). Also supported: Ubuntu 22.04, 24.04 and newer.
See [requirements.md](requirements.md) for hardware and the full dependency list.

```bash
git clone https://github.com/katze6628/Local-Android-Studio.git
cd Local-Android-Studio
chmod +x install.sh
./install.sh
```

Run it as your **normal user** (not with `sudo`); it asks for your password only for system packages and `/opt`.
The installer:

1. checks the Debian/Ubuntu version, CPU architecture, RAM, free disk space and the internet connection;
2. installs missing system packages only (build tools, WebKitGTK/GTK for Tauri, OpenJDK 17 — or 21 on Debian 13 —, git, bubblewrap…);
3. reuses Node.js ≥ 18 if present, otherwise puts the official Node.js LTS in `~/.local/share/local-android-studio/node` (checksum-verified);
4. reuses Rust ≥ 1.77 if present, otherwise installs it with rustup into `~/.cargo`;
5. installs the Android SDK command-line tools (checksum from Google's repository manifest), shows the **Android SDK licence** for you to accept, then installs `platform-tools`, `platforms;android-35` and `build-tools;35.0.0` into `~/Android/Sdk`;
6. prepares a **Gradle Wrapper template** (Gradle 8.11.1, checksum-verified). Every generated project gets its own wrapper — no global Gradle;
7. installs **Ollama** if it is missing (and, only if you have no Ollama configuration yet, limits it to `127.0.0.1`). **No AI model is downloaded** — you pick one after installation;
8. builds the application and installs it into `/opt/local-android-studio`, with the terminal command `local-android-studio`;
9. creates the application-menu entry, the desktop launcher and the icon;
10. runs `./setup-check.sh` and only reports success when every required check passes.

It is safe to run again: present components are reused, interrupted downloads resume, existing configurations are not overwritten,
and everything is logged to `~/.local/share/local-android-studio/logs/`.

Options: `--yes` (non-interactive), `--accept-android-licenses`, `--skip-ollama`, `--skip-sdk`, `--dry-run`.

## First start

Start **Local Android Studio** from the menu, the desktop icon, or `local-android-studio` in a terminal. Then:

1. **AI Models** — the app detects Ollama, LM Studio and OpenAI-compatible servers and lists installed models.
   It suggests models that fit your RAM and disk (only Apache-2.0-licensed coding models are suggested) and warns when a model is too large.
   Download one (e.g. `qwen2.5-coder:14b` with 16 GB+ RAM, `qwen3-coder:30b` with 32 GB), press **Test**, then **Use**.
   Optionally choose different models per step (planning, writing the screens, repairing) and use **Compare models**:
   *Test this model* measures a model on real app-building tasks — planning, a Compose screen, Kotlin type fixes,
   a four-error repair, code quality, speed (exact tokens/s from Ollama) and memory — optionally with a real Gradle
   build, and shows the scores next to the real success rate of the apps you built with that model.
2. **Dashboard** — shows the real status of the AI runtime, the Android toolchain and the system. Any missing piece is listed with the command that fixes it.

## Creating an app

**Create Android App** → describe the app, for example:

> Create a modern fitness tracking application with user registration, login, workout tracking, daily statistics,
> progress charts, workout history and a beautiful dark theme.

Optional settings (all have sensible defaults): name, package name, description, icon (PNG) or generated icon,
minimum/target Android version, primary/secondary color, light/dark/automatic theme, orientation, and one of ten
design styles — Material Design 3, Material You, Minimalist, Modern SaaS, Glassmorphism, iOS-inspired, Dashboard,
Gaming, Neumorphism, Custom — whose tokens (corner radius, spacing, elevation, buttons, cards, navigation, typography,
icons) can be tuned. The style changes the generated Kotlin code, not just a preview.

**Design my app** runs the analysis and writes a specification. If essential information is missing, the AI asks
one or two simple questions; otherwise it uses defaults. You then review and edit everything — overview, features,
screens (kind, data, icon, tab, description), data model, colors — with live phone mockups (clearly labelled as
mockups). **Generate APK** starts the build.

### App Configuration Studio

Before planning, the **App Configuration Studio** on the Create page decides how the app is built technically:

| Category | Options you can choose today | Shown as "not available yet" |
|---|---|---|
| Programming language | Kotlin | Java |
| UI framework | Jetpack Compose | XML Views |
| Data storage | Local files (JSON), No database (memory only) | Room, SQLite, DataStore |
| Architecture | Simple, MVVM | Clean Architecture |
| Minimum Android version | API 24 – 35 | |
| Design | Material 3, Minimalist, Modern, Custom (the style chosen above) | |
| Navigation | Bottom navigation, Drawer, Tabs, Rail, None | |
| Tests | Unit tests, UI tests | |
| Extra functionality | Offline support (always on), Dark mode | API integrations, Multiple languages |
| Security & privacy | Encrypted storage, no backups, no internet, erase button, privacy report, minimal attack surface, incognito keyboard, app lock (PIN / PIN + fingerprint), block screenshots, erase/duress PIN | — |

* **Beginner Mode** picks the recommended settings automatically (and explains each choice); **Advanced Mode** gives
  full control. Every option shows its **pros and cons**.
* A live **compatibility check** shows errors (for example Java with Jetpack Compose, or a minimum version above the
  target version — these block planning), warnings (tabs with more than four main screens, "no database" loses
  data on close) and tips.
* **Profiles**: three built-in (Recommended, Structured (MVVM), Lightweight tool) plus your own, stored locally.
* The configuration goes into the plan (`.las/spec.json` → `tech`), the generator implements it, the AI gets it as
  rules, screens that break it are repaired or replaced, and the check **"Project matches the chosen
  configuration"** verifies minSdk, navigation, ViewModels, storage, tests, Kotlin-only and Compose-only after
  generation. The studio is also available in the plan review (with the real number of main screens) and in the
  template dialog.

### Security, privacy and verifiable builds

Generated apps are private and hardened by default, in the spirit of tools like GrapheneOS:

* **Encrypted storage** — AES-256-GCM with a key created in the Android Keystore, in the **StrongBox** security
  chip when the phone has one (e.g. Pixel's Titan M2). The key never leaves the device.
* **No internet, no backups, no trackers** — the network permission is removed (also any a library adds), data is
  excluded from cloud backups and device transfer, and the finished APK is scanned for 20 tracker/ads/Google Play
  Services signatures.
* **App lock** — optional PIN (PBKDF2, waiting times that survive restarts) or PIN + strong fingerprint; the app
  locks whenever it leaves the screen. Optional erase-after-10-wrong-PINs and a **duress PIN** that silently wipes.
* **Hardening** — only the start activity is exported, empty taskAffinity (no StrandHogg), cleartext traffic off,
  a network security config, tapjacking filtering, an incognito keyboard, screenshot blocking, and R8 on release
  builds that shrinks the app and strips every log call.
* **Verifiable** — every build ships an **SBOM.md** (all FOSS components) and the **APK's SHA-256**; builds are
  **reproducible** (same source → same APK, checked in CI) and the Gradle distribution checksum is pinned. Each
  app also gets a **privacy & security score** (A–F) on the result screen, counting only protections that are
  actually present and verified.

Every generated app is a complete, publishable FOSS project: an MIT `LICENSE`, F-Droid/fastlane metadata and a
README with build and verify instructions.

## How generation works

Local models (7B–30B) cannot reliably write a whole Android project in one answer, so the work is split into stages
and everything that must be exactly right is generated deterministically:

| Stage | What happens |
|---|---|
| 1. Prompt analysis | AI → JSON: purpose, features, screens, navigation, data, permissions, integrations, questions |
| 2. Specification | AI → JSON spec, then **normalised and validated** in Rust (valid package/ids, existing entities, allowed permissions and icons, list+form screen per entity, bottom-nav rules, user choices always win) |
| 3. Design | Design tokens from the chosen style → `Color.kt`, `Tokens.kt`, `Type.kt`, `Theme.kt`, launcher icon |
| 4. Project | Deterministic, pinned, reproducible Gradle project: `settings.gradle.kts`, `build.gradle.kts`, `gradle.properties`, `app/build.gradle.kts`, manifest, resources, `MainActivity`, Navigation, data layer (JSON-file repositories exposed as `StateFlow`), shared components, unit test |
| 5. Implementation | For each screen the AI receives a **working baseline** and a precise **contract** (the generated API) and writes the complete screen |
| 6. Code validation | Static checks and deterministic repairs: imports from missing libraries, icons outside `material-icons-core`, wrong function names/parameters, duplicate declarations, unbalanced braces, TODO markers; one AI round for remaining problems |
| 7. Compilation | The real `./gradlew assembleDebug` (or `assembleRelease` / `bundleRelease`), output streamed live |
| 8. Error correction | Kotlin/AAPT/manifest errors are parsed and grouped per file; only the affected file and its errors go to the AI; identical corrections are never applied twice; a limited number of rounds; a screen that keeps failing is restored to its last working version — **and this is reported** |
| 9. APK validation | File exists and is non-empty, valid ZIP, contains a compiled binary manifest, `classes.dex` and resources; `aapt2 dump badging` (package name, launcher activity, versions); `apksigner verify` (signature, debug vs release key). Optional: unit tests and Android lint |
| 10. Delivery | APK copied to the builds folder with `build-info.json`, `build.log` and the source ZIP |

**Plain language.** While this happens you see a friendly activity feed ("Writing the screens of your app…",
"The “Tasks” screen mixes up two kinds of values. I'm trying to fix it automatically."). If something can't be
fixed, the result screen explains what happened and what you can do; the compiler output, the build log and the
repair log are one click away under *Technical details*.

**Self-repair.** Every compiler error is diagnosed (unknown name, wrong type, wrong parameters, drawing from a click
handler, missing value, syntax, …) and the model gets instructions for that cause. A **feature guard** compares the
code before and after each repair and rejects "fixes" that would remove data operations, navigation or most of the
buttons and inputs. Generated files broken by a hand edit are restored from the plan. Everything is recorded in
`.las/repair-log.json` and summarised in plain words ("The “Tasks” screen: repaired automatically (1 round).").

**Reliability checks.** Before building: every screen exists and is registered, navigation only targets existing
screens, every screen is reachable from the start screen, every referenced resource exists, the manifest and package
are complete, and the code is scanned for common crash patterns (one AI round makes them safe). After building: the
app name and Android versions inside the APK are compared with the plan. Every report shows the **quality level**
reached — *Compiled → Valid app file → Automatic tests → Started on a device* — and says plainly when the app has not
been started on a device yet. Static crash-pattern findings are labelled as such; they are never presented as device tests.

Every requested feature is reported as *implemented*, *incomplete* or *not implemented* (e.g. online services: generated apps work offline).
Network problems, a missing SDK, a wrong JDK or out-of-memory are recognised and explained instead of being "fixed" by the AI.

Pinned versions (all Apache-2.0): Gradle 8.11.1, Android Gradle Plugin 8.7.3, Kotlin 2.1.0 (+ Compose compiler plugin),
compileSdk/targetSdk 35, minSdk 24 by default, Compose BOM 2024.12.01, Navigation Compose 2.8.5. The first build of a
project downloads these dependencies (internet needed once); later builds use the Gradle cache and can run offline.

## The APK and where it goes

```
~/AndroidProjects/Builds/<AppName>/
├── <AppName>-debug.apk      ← the deliverable
├── build-info.json          ← package, size, versions, validation results, build time, notes
├── build.log                ← complete Gradle output (passwords redacted)
└── source-project.zip       ← optional: the Android Studio-compatible project
```

The result screen shows the icon, name, package, size, Android compatibility, build date and duration, every
validation check and test (passed / failed / skipped — never "passed" unless it ran), and the actions
**Download APK** (save dialog), **Show APK location**, **Open build folder**, **Install on connected device**
(with an optional install-and-launch test), **Download source project**, **Rebuild application** and **Continue editing with AI**.

A debug APK is signed with the debug key: fine for your own devices, **not** a production release.

## Changing an app later

**My Applications** → an app opens a three-panel workspace: file explorer · Monaco editor (Kotlin, XML, Gradle,
JSON highlighting, tabs, search, Ctrl+S, autosave) · contextual AI assistant. Ask for things like
*"Add a registration screen"*, *"Make the homepage more modern"*, *"Add a bottom navigation bar"*,
*"Change the primary color to blue and add a statistics screen"*, *"Fix the build errors"*.

The assistant plans the change as an updated specification plus per-screen instructions. Generated files (theme,
navigation, data layer, manifest) are regenerated from the spec; only affected screens are rewritten; new screens
are added. Each change is a **git commit**: the History tab shows every version with its diff and restores any of
them (restoring is itself a new version — nothing is lost). Tick *Rebuild APK afterwards* to get a new APK directly.

## Design Studio (visual editor)

A structured UI tree (Column, Row, Card, Text, Button, TextField, Image, Icon, List, Chart, Switch, Checkbox,
Dialog, BottomBar, Spacer, Divider) edited with drag & drop, a component hierarchy and a property panel (text,
colors, typography, size, spacing, padding, alignment, width, visibility, actions such as *open screen*, *go back*,
*show a message*, data binding for lists and charts). **Apply to project** translates the tree into Jetpack Compose
(`ui/screens/<Screen>Screen.kt`), validates it and commits it; the tree is stored in `.las/designs/`.
The canvas is a mockup; the real result is the rebuilt APK.

## Templates

Twenty real starter apps. Data apps — Fitness, Finance, E-commerce, Chat, Social media, Notes, Secure Notes,
To-do, Weather, Music, Productivity, Habit tracking, Calendar, Recipes, Dashboard — with functional code (data
persistence, lists with search/filter, add/edit/delete forms, dashboards, statistics with charts, settings, local
accounts where relevant). And non-CRUD apps that show the generator is not limited to lists — Tip Calculator, BMI
Calculator, Length Converter (calculators with compiled formulas), Pomodoro Timer, Tally Counter, Dice & Decision
(a randomizer), and simple games — Tic-Tac-Toe, Guess the Number and Rock Paper Scissors. They build into
an APK **without any AI** and can then be changed in natural language. CI builds every template into a real,
verified APK on each push and runs it on an emulator. All templates work offline.

## Preview, devices and the emulator

* **Describe a change** under the preview, e.g. *"Make the background dark blue and put the settings button at the top right"*. The plan and code are updated (background color is part of the design system; buttons are added to the screen), the preview refreshes, and the change is a new version in History.
* **Real screenshots**: *See the real app* installs the latest APK on a connected phone or emulator, starts it and shows a screenshot of the real running app (kept in `.las/screenshots/`), separate from the mockups.
* **Static preview**: phone mockups of every screen in light/dark and portrait/landscape, generated from the spec and tokens, always labelled as mockups.
* **Real device**: connect a phone with USB debugging; *Install on connected device* uses `adb install`. *Install & launch test* also launches the app, waits 5 s, checks the process is alive and reads the crash log — and reports exactly that.
* **Emulator (optional)**: install with `sdkmanager emulator "system-images;android-35;google_apis;x86_64"`, create a device with `avdmanager create avd -n Pixel -k "system-images;android-35;google_apis;x86_64"`, then start it from Settings › Android or the Preview tab. The emulator is never required to build APKs.

## Release signing

Per app, in the **Signing** tab: create a new PKCS12 keystore with OpenJDK's `keytool`, or use an existing one.
Keystores and their passwords live in `~/.config/local-android-studio/signing/` (folder 0700, files 0600), are passed
to Gradle only through environment variables (the generated `build.gradle.kts` contains no secrets), and are redacted
from every log. Then build a **Release APK** or an **App Bundle (AAB)**. Keep a backup of your keystore.

## Command line

The same engine works headless:

```bash
local-android-studio cli templates                         # list templates
local-android-studio cli template todo --name "My Tasks"   # build a template into an APK (no AI)
local-android-studio cli template todo --config "Structured (MVVM),min_sdk=26"   # …with a configuration
local-android-studio cli config                            # list all configuration options and their status
local-android-studio cli generate "A habit tracker with streaks and a dark theme" --model qwen2.5-coder:14b   # full AI pipeline
local-android-studio cli build <project-id-or-folder> --build release
local-android-studio cli modify <project-id-or-folder> "Make the background dark blue"
local-android-studio cli benchmark qwen2.5-coder:14b --with-build   # measure a model
local-android-studio cli validate app.apk com.example.app
local-android-studio cli check                             # toolchain + AI status
```

Progress goes to stderr, a JSON report to stdout; the exit code is 0 only for a verified APK.

## Paths

| What | Where |
|---|---|
| Application | `/opt/local-android-studio` (command: `/usr/local/bin/local-android-studio`) |
| Settings | `~/.config/local-android-studio/settings.json` |
| Signing keys | `~/.config/local-android-studio/signing/` |
| App data (project index, logs, wrapper template) | `~/.local/share/local-android-studio` |
| Projects | `~/AndroidProjects/<AppName>` |
| APKs | `~/AndroidProjects/Builds/<AppName>` |
| Android SDK | `~/Android/Sdk` (or `$ANDROID_HOME`) |
| AI models | Ollama's standard storage |

## Updating and uninstalling

```bash
./update.sh       # or /opt/local-android-studio/scripts/update.sh
./uninstall.sh    # or /opt/local-android-studio/scripts/uninstall.sh
```

`update.sh` pulls the newest version (`git pull --ff-only`), rebuilds and reinstalls the application, and verifies
afterwards that your projects, APKs, settings and signing keys are untouched. AI models and the SDK are not touched.

`uninstall.sh` removes the application, terminal command, menu entry, desktop launcher and icons. It then **asks**
about each kind of data — projects, APKs, settings/signing keys (with a warning), app data, the Android SDK, AI models,
the Ollama settings it added — and the default for all user data is **keep**. Nothing is deleted silently.

## Security

AI-generated code is treated as untrusted:

* The AI never runs commands. Only an allowlist of programs is ever started (`gradlew` with allowlisted tasks, `java`,
  `keytool`, `aapt2`, `apksigner`, `adb`, `emulator`, `git` with allowlisted subcommands) — never a shell, never as root
  (the app refuses to build as root; the launcher refuses to start as root).
* Every path from the AI or the UI is resolved inside its base folder; `..`, absolute paths and symlinks that leave it are
  refused. The AI may only write source/resource file types; it can never touch `gradlew`, the wrapper or `local.properties`.
* Files are written atomically; secrets with mode 0600.
* Optional **bubblewrap sandbox** for Gradle (Settings › Build): only the project, `~/.gradle`, `~/.android` and the
  builds folder are writable and the rest of your home folder is hidden (approach taken from OpenKatzeAI).
* The frontend can only call the app's own commands (Tauri capabilities: no shell, no filesystem plugin) and has a strict CSP.
  Paths it passes are checked against the projects/builds/data folders.
* AI providers are contacted only on the configured local URLs, never through a proxy.

See [SECURITY.md](SECURITY.md).

## Testing

| Test | Where |
|---|---|
| Rust unit tests (spec normalisation, scaffold, Kotlin checks, error parsing, plain explanations, diagnosis, feature guard, project checks on every template, APK structure, security, model statistics, benchmark, designer) | `cd app/src-tauri && cargo test` |
| End-to-end pipeline with a mock AI and a Gradle test double: spec → project → AI screens → compile error → diagnosed AI fix (logged, explained in plain words) → rebuild → validation honesty and quality level → AI modification (acceptance test E) → preview change (background + settings button) → model benchmark | `app/src-tauri/tests/pipeline_e2e.rs` |
| Every template generated and built with the **real** Android SDK and Gradle, APK verified with aapt2/apksigner, unit tests run | GitHub Actions (`.github/workflows/ci.yml`), APKs uploaded as artifacts |
| Five **configuration variants** (MVVM + drawer, tabs + memory only + no dark mode, rail + MVVM without tests, lightweight profile, drawer + API 33) built for real and checked against their configuration | CI |
| Every built app **installed and started on an Android emulator**, 500 random inputs, generated instrumented tests (UI test of the navigation, data survives a restart) | CI (`tests/ci/device-tests.sh`) |
| Frontend type check and build, shellcheck, installer dry run | CI |
| Acceptance tests C, D, E with a **real local model** (Ollama + qwen2.5-coder:7b on the CI machine) | GitHub Actions › *AI end-to-end* (started manually) |

The status of the acceptance tests from the specification is tracked honestly in [docs/ACCEPTANCE.md](docs/ACCEPTANCE.md).

## Architecture

Tauri 2 (Rust) + React + TypeScript, Monaco Editor (bundled, offline), SQLite for project metadata, JSON for settings,
the filesystem for projects and APKs. See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

Reused from OpenKatzeAI: the installer approach (Ollama installation and localhost-only drop-in, desktop entries,
re-runnable steps), the uninstaller's ask-before-deleting flow, path containment and atomic writes, the bubblewrap
sandbox, and the mock-Ollama testing idea.

## Known limitations

* **Java, XML layouts, Room, SQLite, DataStore, Clean Architecture, API integrations and multiple languages** are not
  generated yet; the App Configuration Studio shows them as "not available yet" and refuses them.
* Generated apps are **offline-first**: data lives on the device; online backends/APIs are listed as not implemented.
* **ARM64**: the app and AI work, but Google publishes Android build tools (aapt2) for x86_64 Linux only.
* Quality depends on the local model. 14B+ coding models need far fewer fix rounds than 3B–7B models.
* The visual editor generates new screen code from its tree; it does not parse hand-written Compose code back into a tree.

## Licences

Local Android Studio is free software: **GNU GPL v3 or later** ([LICENSE](LICENSE)).
All components are open source (MIT, Apache-2.0, BSD, ISC, MPL-2.0, GPL+CE for OpenJDK) — see
[THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md). **The one exception** is Google's Android SDK binaries
(command-line tools, platform, build-tools, platform-tools), which are required to build APKs and are distributed
under Google's Android SDK License Agreement. They are not shipped with this project; the installer downloads them
from Google and asks you to accept that licence. LM Studio is proprietary and is supported only as an external API.
