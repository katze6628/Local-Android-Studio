# Requirements

## Operating system

| | |
|---|---|
| Official | Debian 12 Bookworm, Debian 13 Trixie |
| Supported | Ubuntu 22.04, Ubuntu 24.04 and newer compatible releases |
| Architecture | x86_64 (full support). ARM64: app and AI work; Android build tools from Google are x86_64-only |

## Hardware

| | Minimum | Recommended |
|---|---|---|
| RAM | 8 GB (small 3B–7B models, slow builds) | 16 GB (7B–14B models), 32 GB+ for 30B models |
| Disk | 15 GB free (SDK ≈ 3 GB, Gradle caches ≈ 3 GB, build ≈ 3 GB) + model size | 50 GB+ |
| GPU | not required | NVIDIA/AMD GPU with 8–24 GB VRAM makes AI generation much faster |
| Internet | once, for the installation and the first Gradle build of each dependency set | — |

## Installed by `install.sh` (only when missing)

| Component | Licence | How |
|---|---|---|
| build-essential, curl, wget, git, unzip, zip, file, pkg-config, python3, ca-certificates | GPL/MIT/etc. | apt |
| libwebkit2gtk-4.1-dev, libgtk-3-dev, librsvg2-dev, libsoup-3.0-dev, libssl-dev, patchelf, libayatana-appindicator3-dev | LGPL/GPL/Apache | apt (Tauri) |
| xdg-utils, bubblewrap | MIT/LGPL | apt |
| OpenJDK 17 (21 on Debian 13) | GPL-2.0 + Classpath Exception | apt |
| Node.js LTS ≥ 18 + npm | MIT / Artistic-2.0 | system package, else official tarball (SHA-256 verified) in `~/.local/share/local-android-studio/node` |
| Rust ≥ 1.77 + Cargo | MIT / Apache-2.0 | system package, else rustup into `~/.cargo` |
| Android SDK command-line tools, platform-tools (ADB), build-tools 35.0.0, platform android-35 | **Android SDK License (proprietary)** | downloaded from Google (SHA-1 from Google's manifest); licence accepted by you |
| Gradle Wrapper template (Gradle 8.11.1) | Apache-2.0 | services.gradle.org (SHA-256 verified) |
| Ollama | MIT | official installer |

Generated projects always use their own Gradle Wrapper; no global Gradle is needed.

## Not installed automatically

* **AI models** — choose one in the app (AI Models). Suggested: `qwen2.5-coder:7b` (8 GB RAM), `qwen2.5-coder:14b` (16 GB),
  `gpt-oss:20b`, `devstral:24b`, `qwen3-coder:30b` (24–32 GB). All suggested models are Apache-2.0.
* **Android emulator** (optional): `sdkmanager emulator "system-images;android-35;google_apis;x86_64"`.
* **LM Studio** (optional, proprietary) or **llama.cpp** (MIT) as alternatives to Ollama.

## Libraries in the application

Rust: tauri, tauri-plugin-dialog, tauri-plugin-opener, serde, tokio, reqwest (rustls), rusqlite (bundled SQLite),
zip, sysinfo, regex, sha2, walkdir, chrono, uuid. Frontend: React, @tauri-apps/api, Monaco Editor, lucide-react, Vite, TypeScript.
See [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).

## Libraries in generated Android apps

AndroidX Core KTX, Lifecycle, Activity Compose, Jetpack Compose (BOM 2024.12.01: UI, Material 3, material-icons-core),
Navigation Compose, JUnit 4 for unit tests — all Apache-2.0 / EPL-1.0 (JUnit). Data persistence uses `org.json`
from the Android framework; no extra database library.
