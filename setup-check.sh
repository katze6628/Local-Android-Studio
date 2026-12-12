#!/usr/bin/env bash
# Checks that everything Local Android Studio needs actually works. Reports only what it really tested.
#
#   ./setup-check.sh            full check
#   ./setup-check.sh --repair   also recreate the Gradle wrapper template if it is missing
#
# Exit code 0 only when all required checks pass.
set -uo pipefail
DIR="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=scripts/lib.sh
if [ -f "$DIR/scripts/lib.sh" ]; then . "$DIR/scripts/lib.sh"; else . "$DIR/lib.sh"; fi

REPAIR=0; AFTER_INSTALL=0
for a in "$@"; do
  case "$a" in --repair) REPAIR=1 ;; --after-install) AFTER_INSTALL=1 ;; -h|--help) sed -n '2,8p' "$0"; exit 0 ;; esac
done
[ "$AFTER_INSTALL" = "1" ] || printf '%s%s — setup check%s\n' "$C_BOLD" "$APP_NAME" "$C_RESET"
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
[ -x "$NODE_DIR/bin/node" ] && export PATH="$NODE_DIR/bin:$PATH"

FAILED=0
pass()  { ok "$1"; }
bad()   { fail "$1"; [ -n "${2:-}" ] && info "   fix: $2"; FAILED=$((FAILED + 1)); }
note()  { warn "$1"; }

step "System"
info "$(os_name) · $(uname -m) · $(ram_gb) GB RAM · $(free_gb "$HOME") GB free"
[ "$(id -u)" -ne 0 ] && pass "Running as a normal user" || bad "Running as root" "run the app and these scripts as your normal user"

step "Desktop application"
APPBIN=""
for c in "$OPT_DIR/bin/$APP_ID" "$DIR/app/src-tauri/target/release/$APP_ID"; do [ -x "$c" ] && { APPBIN="$c"; break; }; done
if [ -n "$APPBIN" ]; then
  if out="$("$APPBIN" --version 2>&1)"; then pass "Binary runs: $out ($APPBIN)"; else bad "Binary does not run: $out" "./install.sh"; fi
  missing="$(ldd "$APPBIN" 2>/dev/null | grep 'not found' || true)"
  [ -z "$missing" ] && pass "All shared libraries found (GTK, WebKitGTK)" || bad "Missing libraries: $missing" "sudo apt install libwebkit2gtk-4.1-0 libgtk-3-0"
  have local-android-studio && pass "Terminal command: $(command -v local-android-studio)" || note "Terminal command 'local-android-studio' not on PATH"
  [ -f "$HOME/.local/share/applications/$APP_ID.desktop" ] && pass "Application menu entry" || note "No application menu entry"
  if [ -n "${DISPLAY:-}${WAYLAND_DISPLAY:-}" ] && [ "${LAS_CHECK_GUI:-1}" = "1" ]; then
    # Start the GUI for a few seconds to prove it launches, then close it.
    "$APPBIN" >/tmp/las-gui-check.log 2>&1 &
    pid=$!
    sleep 6
    if kill -0 "$pid" 2>/dev/null; then pass "Desktop application starts (window ran for 6 s)"; kill "$pid" 2>/dev/null; wait "$pid" 2>/dev/null
    else bad "Desktop application exited right after start: $(tail -n 3 /tmp/las-gui-check.log)" "see /tmp/las-gui-check.log"; fi
  else
    note "No graphical session: GUI start not tested (binary and libraries are OK)"
  fi
else
  bad "Application binary not found" "./install.sh"
fi

step "Java"
JH="$(java_home_detect || true)"
if [ -n "$JH" ] && "$JH/bin/java" -version >/dev/null 2>&1; then pass "Java works: $("$JH/bin/java" -version 2>&1 | head -n1) ($JH)"
else bad "No working JDK" "sudo apt install openjdk-17-jdk-headless   (Debian 13: openjdk-21-jdk-headless)"; fi

step "Android SDK ($SDK_DIR)"
SM="$(sdkmanager_bin)"
[ -x "$SM" ] && pass "sdkmanager present" || bad "sdkmanager missing" "./install.sh"
[ -f "$SDK_DIR/licenses/android-sdk-license" ] && pass "SDK licences accepted" || bad "SDK licences not accepted" "$SM --licenses"
[ -d "$SDK_DIR/platforms/$ANDROID_PLATFORM" ] && pass "Platform $ANDROID_PLATFORM" || bad "Platform $ANDROID_PLATFORM missing" "$SM \"platforms;$ANDROID_PLATFORM\""
AAPT2="$SDK_DIR/build-tools/$BUILD_TOOLS/aapt2"
if [ -x "$AAPT2" ] && "$AAPT2" version >/dev/null 2>&1; then pass "Build tools $BUILD_TOOLS work ($("$AAPT2" version 2>&1 | head -n1))"
else bad "Build tools $BUILD_TOOLS missing or not runnable" "$SM \"build-tools;$BUILD_TOOLS\""; fi
if [ -x "$SDK_DIR/build-tools/$BUILD_TOOLS/apksigner" ] && JAVA_HOME="$JH" "$SDK_DIR/build-tools/$BUILD_TOOLS/apksigner" version >/dev/null 2>&1; then pass "apksigner works"
else bad "apksigner not runnable" "$SM \"build-tools;$BUILD_TOOLS\""; fi
ADB="$SDK_DIR/platform-tools/adb"
if [ -x "$ADB" ] && "$ADB" version >/dev/null 2>&1; then pass "ADB works: $("$ADB" version | head -n1)"; else bad "ADB missing" "$SM platform-tools"; fi
[ -x "$SDK_DIR/emulator/emulator" ] && pass "Emulator installed (optional)" || note "Emulator not installed (optional; not needed to build APKs)"

step "Gradle wrapper"
if [ ! -x "$WRAPPER_TEMPLATE/gradlew" ] && [ "$REPAIR" = "1" ]; then
  info "Recreating the wrapper template…"; "$DIR/install.sh" --yes --skip-ollama --skip-sdk --update >/dev/null 2>&1 || true
fi
if [ -x "$WRAPPER_TEMPLATE/gradlew" ]; then
  # Running the wrapper downloads Gradle $GRADLE_VERSION into ~/.gradle once (later builds reuse it).
  if out="$(cd "$WRAPPER_TEMPLATE" && JAVA_HOME="$JH" ./gradlew --version --no-daemon -q 2>&1)"; then
    pass "Gradle Wrapper works: $(echo "$out" | grep -m1 '^Gradle')"
  else
    bad "Gradle Wrapper failed: $(echo "$out" | tail -n 2)" "check the internet connection for the first run"
  fi
else
  bad "Gradle wrapper template missing ($WRAPPER_TEMPLATE)" "./setup-check.sh --repair"
fi

step "Local AI"
if have ollama; then
  pass "Ollama installed: $(ollama --version 2>/dev/null | tail -n1)"
  if v="$(curl -fsS --max-time 4 http://127.0.0.1:11434/api/version 2>/dev/null)"; then
    pass "Ollama API reachable: $v"
    n="$(curl -fsS --max-time 4 http://127.0.0.1:11434/api/tags 2>/dev/null | python3 -c 'import json,sys; print(len(json.load(sys.stdin).get("models", [])))' 2>/dev/null || echo 0)"
    [ "$n" -gt 0 ] && pass "$n local model(s) installed" || note "No model installed yet: choose one in the app under 'AI Models'"
  else
    bad "Ollama API not reachable on 127.0.0.1:11434" "sudo systemctl start ollama   (or: ollama serve)"
  fi
else
  if curl -fsS --max-time 3 http://127.0.0.1:1234/v1/models >/dev/null 2>&1 || curl -fsS --max-time 3 http://127.0.0.1:8080/v1/models >/dev/null 2>&1; then
    pass "An OpenAI-compatible local AI server is reachable"
  else
    bad "No local AI runtime found" "./install.sh (installs Ollama) or start LM Studio / llama-server"
  fi
fi

step "Folders"
for d in "$PROJECTS_DIR" "$BUILDS_DIR" "$CONFIG_DIR" "$DATA_DIR"; do
  [ -d "$d" ] && [ -w "$d" ] && pass "$d" || bad "$d missing or not writable" "mkdir -p \"$d\""
done

echo
if [ "$FAILED" -eq 0 ]; then printf '%sAll required checks passed.%s\n' "$C_GREEN$C_BOLD" "$C_RESET"; exit 0
else printf '%s%d required check(s) failed.%s\n' "$C_RED$C_BOLD" "$FAILED" "$C_RESET"; exit 1; fi
