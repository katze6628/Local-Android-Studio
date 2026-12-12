# Changelog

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
