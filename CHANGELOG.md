# Changelog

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
