# Changelog

## 0.5.0 — 2026-12-13 — Simple games

* New app category: **simple games**, each fully implemented deterministically (they work regardless of the AI model):
  * **tictactoe** — a two-player tic-tac-toe game on a 3×3 board, with win/draw detection and a new-game reset.
  * **guess** — a "guess the number" game; the app picks a secret number in a range and gives higher/lower hints,
    counting your tries. Safe numeric parsing (never crashes on odd input).
  * **rps** — rock–paper–scissors against the device, with a running win/loss/draw score.
* The "can't make games" notice now fires only for games with moving graphics, physics or levels; it tells the user
  which simple games *can* be built, and these three no longer trigger the warning.
* Three new templates: Tic-Tac-Toe, Guess the Number, Rock Paper Scissors (24 total), in a new "Games" category.
* All three are verified on a real Android emulator in CI (install, launch, 500 random monkey events, no crash/ANR).

## 0.4.0 — 2026-12-13 — Beyond CRUD: calculators, counters and timers

* The generator is no longer limited to list/form apps over "entities". New screen kinds, each fully implemented
  deterministically (they work regardless of the AI model):
  * **calculator / converter** — input fields and computed results. Formulas are compiled from a safe mini-language
    (`+ - * / %`, parentheses, the input names, and round/floor/ceil/abs/sqrt/min/max/pow/clamp/log/ln/iff) into real
    Kotlin; nothing from the plan is ever copied verbatim into code. Supports dropdown inputs with numeric values
    (e.g. unit/currency conversion).
  * **counter** — tap-up/down counters with a reset (scores, reps, tally).
  * **timer** — countdown or stopwatch with start/pause/reset.
  * **randomizer** — pick a random item from a list or a number in a range (dice, coin flip, decision maker).
* The AI now chooses the right app shape instead of forcing everything into a CRUD list; an app may have no entities
  at all. Tool screens are built directly and never sent to the model.
* Six new templates: Tip Calculator, BMI Calculator, Length Converter, Pomodoro Timer, Tally Counter, Dice & Decision (21 total).
* Code quality: all clippy lints fixed and enforced in CI; large Kotlin templates moved to `android/kt/*.kt`
  (scaffold.rs almost halved); robustness tests prove every baseline screen is valid for every template×config;
  clearer AI errors (model not pulled, wrong API key); a frontend event-buffer memory cap.

## 0.3.0 — 2026-12-12 — More complex apps & App Configuration Studio

* **Security & privacy** category in the App Configuration Studio, on by default: **encrypted storage**
  (AES-256-GCM, key in the Android Keystore, existing data converted; an emulator test proves the saved file is
  unreadable), **no backups** (allowBackup off + data extraction rules), **no internet access** (network
  permissions removed, also from libraries), an **Erase all data** button (also destroys the key) and a
  **privacy report** (settings section + PRIVACY.md). After every build the APK is checked: no network permission,
  backups off, and its code is scanned for 20 tracker/ads/Google Play Services signatures. Local accounts use
  PBKDF2 (120,000 rounds) with constant-time comparison and no account-existence leaks. New profile
  “Maximum privacy”. The AI contract forbids logging, network code and storage outside the repositories.
* **App lock**: optional PIN (≥6 digits, PBKDF2, growing waiting times that survive restarts) or PIN + strong
  (class 3) fingerprint; the app locks whenever it leaves the screen. Optional **erase after 10 wrong PINs** and a
  **duress PIN** that silently erases everything. **Block screenshots** (FLAG_SECURE, hidden in recent apps),
  **minimal attack surface** (only the start activity exported, empty taskAffinity, cleartext traffic off, network
  security config, tapjacking filter), **incognito keyboard** (no learning/suggestions), and the data key placed in
  the **StrongBox** security chip when the phone has one. New profile is the full "Maximum privacy".
* **Verifiable builds**: every delivered app gets an **SBOM.md** (all components with versions and licences, all
  FOSS) and the **APK's SHA-256**, shown on the result screen. CI proves the generated apps are **reproducible**:
  building the same source twice from different folders yields the same APK apart from the signature.
* **Hardening & verifiable builds**: minimal attack surface (only the start activity exported, empty taskAffinity,
  cleartext traffic off, network security config, tapjacking filter), incognito keyboard, data key in the StrongBox
  chip when available, R8 on release builds (shrink + strip all logging), an **SBOM.md** and the **APK SHA-256** per
  build, **reproducible builds** (verified in CI), a pinned Gradle distribution checksum, and a **privacy & security
  score** (A–F) on the result screen. Each generated app is a complete FOSS project with an MIT licence and
  F-Droid/fastlane metadata.
* Thinking models (Qwen3, DeepSeek-R1) no longer produce empty screens; game requests are told honestly that games
  are not supported yet.

* **App Configuration Studio** (Create page, plan review, template dialog): choose programming language, UI
  framework, data storage, architecture, minimum Android version, design, navigation, tests and extra
  functionality before generating. **Beginner Mode** picks proven settings automatically and explains why;
  **Advanced Mode** gives full control. Every option shows its pros and cons. A live compatibility check shows
  errors (block generation), warnings and tips. Configurations are saved as **profiles** (three built-in, any number
  of your own). Options that are not implemented yet (Java, XML Views, Room, SQLite, DataStore, Clean Architecture,
  API integrations, multiple languages) are visible but cannot be chosen.
* The configuration really changes the generated project: drawer and tab navigation (new), MVVM with a ViewModel per
  entity, memory-only storage, switchable unit and UI tests, a generated Compose **UI test** that opens every main
  screen, dark mode on/off, minimum SDK. The AI receives the configuration as rules; screens that break them are
  repaired or replaced, and the check "Project matches the chosen configuration" verifies the result.
  CLI: `--config "<profile>,key=value,…"` and `cli config`.
* **Choice fields and relations**: categories, priorities and statuses as fixed options (chips, filters,
  statistics); items that belong to another item (time entry → project, cart line → product, message →
  conversation) with a picker, the related name in lists and "linked items" on detail screens.
* **Sorting** in every list (newest, oldest, A–Z, by date, by number, by choice).
* **Runs on a device in CI**: every template and five configuration variants are installed on an Android emulator,
  started, driven with random input and tested with the generated instrumented tests (data survives a restart).

## 0.2.0 — 2026-12-12 — Autonomous development & reliability

See [docs/ANALYSIS.md](docs/ANALYSIS.md) for the analysis that led to these changes.

* **Zero programming experience**: technical output is never the end result. Build errors are translated into
  plain English about the app ("The “Tasks” screen uses something that doesn't exist. I'm trying to fix it
  automatically."); every build shows a plain activity feed; failure screens explain what happened and what you can
  do; compiler output, logs and the repair log are under "Technical details". Friendlier wording throughout
  (app plan, "Build my app", screen types in plain words, "For testing / For publishing").
* **Intelligent self-repair**: each compiler error gets a diagnosed cause with cause-specific instructions for the
  model; a **feature guard** rejects "fixes" that remove data operations, navigation or most interactive elements;
  generated files broken by hand edits are restored from the plan; helper files can be repaired; a structured
  **repair log** (`.las/repair-log.json`) and a plain summary appear in every report. Loop limits and the
  no-repeated-fix rule stay.
* **Reliability checks** before every build: every screen exists and is in the navigation, navigation only targets
  existing screens, every screen is reachable from the start screen, all referenced resources exist, manifest and
  package are complete, and a scan for common crash patterns (`!!`, `.first()` on lists that may be empty, parsing
  typed text with `toInt()`, dividing by a list size, blocking calls, network code without permission) with one
  AI round to make them safe. After the build: app name and Android versions in the APK are compared with the plan.
* **Quality level** in every report: Compiled → Valid app file → Automatic tests → Started on a device, with
  "not started on a device yet" stated plainly.
* **Model intelligence**: optional separate models for planning, writing and repairing; every build records the
  model(s) and how it went; **Compare models** shows real build statistics per model next to a **benchmark** that
  measures planning, Compose, Kotlin, problem solving, code quality, speed (exact tokens/s from Ollama) and memory
  (Ollama `/api/ps`), optionally with a real Gradle build. CLI: `cli benchmark <model> [--with-build]`.
* **Visual preview**: "Describe a change" directly under the preview (e.g. "Make the background dark blue and put the
  settings button at the top right") — the preview updates; a background color token in the design system;
  **real screenshots** of the installed app from a phone or emulator, clearly separated from the mockups.
  The project workspace now opens on "Preview & changes".
* CLI: `--model` / `--provider` options; the only installed model is used when none is selected.
* Tests: 34 unit tests (explanations, diagnosis, feature guard, project checks on every template, benchmark task,
  background colors, model statistics/migrations) and an extended end-to-end test (repair log, plain events,
  quality level, model statistics, the preview change and the benchmark).

## 0.1.0 — 2026-12-12

First version.

* Desktop app (Tauri 2 + React + TypeScript) with Dashboard, Create Android App, My Applications (workspace with
  file explorer, Monaco editor and AI assistant), AI Models, Design Studio, Build History, Templates, Settings and a
  dedicated APK result screen.
* Generation engine in ten stages with a deterministic, pinned Gradle/Compose scaffold, AI-written screens from
  baselines and a contract, static checks and repairs, the real Gradle build, a targeted build-fix loop and APK
  validation with `aapt2` and `apksigner`.
* Local AI providers: Ollama (detect, list, show, pull with progress, delete with confirmation, test),
  LM Studio and OpenAI-compatible servers; RAM/disk-aware model suggestions (Apache-2.0 models only).
* Ten design styles with tunable tokens that change the generated code.
* AI modifications with incremental regeneration and git-based history/restore.
* Visual design editor (component tree → Compose).
* Fourteen templates that build without AI.
* Debug/release APK and AAB builds; release signing with keytool-generated or existing keystores.
* Device install and launch test via ADB; emulator start.
* Headless CLI (`local-android-studio cli …`).
* One-script installer for Debian 12/13 and Ubuntu 22.04/24.04+, `update.sh`, `uninstall.sh`, `setup-check.sh`.
* Tests: Rust unit tests, an end-to-end pipeline test with a mock AI, and CI that builds every template into a real APK.
