# Security

Local Android Studio runs AI-generated code through a compiler on your computer. It treats everything the AI
produces as untrusted.

## Threat model

* The AI (or a manipulated prompt) may produce malicious file paths, shell commands or code.
* Generated Android code runs on a phone or emulator, not on the host — but the **Gradle build** runs on the host,
  and Gradle build scripts can execute arbitrary code.

## Measures

| Risk | Measure |
|---|---|
| AI runs commands | The AI never runs anything. Only these programs are started, without a shell: the project's `gradlew` with an allowlist of tasks/flags, `java`, `keytool`, `aapt2`, `apksigner`, `adb`, `emulator`, `git` with an allowlist of subcommands (`security.rs`, `runner.rs`). |
| AI edits build scripts | Gradle files are generated deterministically from the spec. The AI only writes screen files (`ui/screens/*.kt`) during generation; in the editor/assistant it may only write source/resource types and can never write `gradlew`, `gradle/wrapper/*`, `local.properties`, `.sh`, `.jar`. A user can still edit any allowed file by hand — review what you build. |
| Path traversal | Every relative path is resolved inside the project; absolute paths, `..` and symlinks that leave the folder are refused (`security::inside`). Frontend paths are checked against the projects/builds/data folders. |
| Root | Builds are refused when running as root; the launcher refuses to start as root; scripts refuse to run as root and use `sudo` only for apt and `/opt`. |
| Host access during builds | Optional bubblewrap sandbox (Settings › Build): read-only system, only project, `~/.gradle`, `~/.android`, builds folder writable, rest of `$HOME` hidden. Network stays available for dependency downloads. |
| Credential leakage | Signing passwords are stored with mode 0600 in `~/.config/local-android-studio/signing/`, passed only as environment variables, handed to `keytool` via `-storepass:env`, and redacted from all logs and build output. The OpenAI-compatible API key (if any) is masked in the UI. |
| Frontend compromise | Tauri capabilities allow only the app's own commands and save/open dialogs; no shell or filesystem plugin; strict CSP; no remote content (Monaco is bundled). |
| Data exfiltration by the app | AI providers are only contacted on the configured local URLs and never through a proxy. No telemetry. |
| Supply chain | Pinned versions in generated projects; Node.js, Gradle and SDK downloads are checksum-verified. |

## Reporting a vulnerability

Please open a private security advisory on GitHub (Security › Report a vulnerability) for
`katze6628/Local-Android-Studio`, or an issue without exploit details.
