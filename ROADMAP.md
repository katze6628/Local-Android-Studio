# Roadmap

Honest list of what is not there yet, roughly in order of priority.

1. **Real-model benchmark**: a reproducible set of prompts (including acceptance test C) run against several local
   models, with build-success rates and fix-round counts published per model.
2. **XML layout mode** (the option exists in the UI but is disabled): View-based layouts + Activities/Fragments.
3. **Room database option** for larger data sets (KSP), selectable per entity, while keeping the JSON repositories as the default.
4. **Visual editor round-trip**: import existing AI-written Compose screens into the component tree.
5. **Emulator management in the UI**: download a system image and create an AVD with one click.
6. **Instrumented UI tests** (Compose test rule) generated per screen and run on the emulator.
7. **Online integrations** with explicit user consent (REST APIs with Ktor/OkHttp), reported per feature.
8. **Translations** of the interface (Dutch first) and multi-language string resources in generated apps.
9. **Debian package / Flatpak** of the desktop application in addition to the source installer.
10. **ARM64 build tools**: integrate a community aapt2 build or document a box64/qemu-user setup.
