# Third-party components and licences

Local Android Studio itself: **GPL-3.0-or-later**.

## Desktop application

| Component | Licence |
|---|---|
| Tauri 2, tauri-plugin-dialog, tauri-plugin-opener | MIT / Apache-2.0 |
| WebKitGTK, GTK 3 (system libraries) | LGPL-2.1+ |
| serde, serde_json, tokio, reqwest, rustls, futures-util | MIT / Apache-2.0 |
| rusqlite (+ bundled SQLite) | MIT (SQLite: public domain) |
| zip, sysinfo, regex, sha2, hex, walkdir, dirs, chrono, uuid, thiserror, anyhow, once_cell, log | MIT / Apache-2.0 / Unlicense |
| React, React DOM | MIT |
| Monaco Editor, @monaco-editor/react | MIT |
| lucide-react (icons) | ISC |
| Vite, TypeScript, @vitejs/plugin-react | MIT / Apache-2.0 |
| @tauri-apps/api, @tauri-apps/cli | MIT / Apache-2.0 |

## Toolchain

| Component | Licence |
|---|---|
| OpenJDK 17/21 | GPL-2.0 with Classpath Exception |
| Gradle (wrapper) | Apache-2.0 |
| Android Gradle Plugin, Kotlin, Compose compiler plugin | Apache-2.0 |
| Node.js / npm | MIT / Artistic-2.0 |
| Rust / Cargo / rustup | MIT / Apache-2.0 |
| git | GPL-2.0 |
| bubblewrap | LGPL-2.0+ |
| Ollama | MIT |
| llama.cpp (optional alternative) | MIT |
| **Android SDK command-line tools, build-tools, platform-tools, platforms** | **Android Software Development Kit License Agreement (proprietary)** — not distributed with this project; downloaded from Google by the installer after you accept the licence. Required to build APKs; no free replacement for current Android versions exists. |
| LM Studio (optional) | proprietary — only its local HTTP API is used; no code is included |

## Libraries in generated Android apps

| Component | Licence |
|---|---|
| AndroidX (core-ktx, lifecycle, activity-compose, navigation-compose) | Apache-2.0 |
| Jetpack Compose (ui, material3, material-icons-core) | Apache-2.0 |
| Material Icons path data used for launcher glyphs | Apache-2.0 |
| JUnit 4 (unit tests only) | EPL-1.0 |

## AI models

Models are not part of this project. The model suggestions in the app only list models with an OSI-approved licence
(Apache-2.0). Check the licence of any other model you download.
