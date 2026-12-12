#!/usr/bin/env bash
# Local Android Studio — one-script installer for Debian 12/13 and Ubuntu 22.04/24.04+.
#
#   chmod +x install.sh
#   ./install.sh
#
# Options:
#   --yes                       answer every question with its default (non-interactive)
#   --accept-android-licenses   accept the Android SDK licences without showing them (only if you have read them)
#   --skip-ollama               do not install Ollama
#   --skip-sdk                  do not install the Android SDK
#   --dry-run                   only show what would be done
#   --update                    used by update.sh: rebuild and reinstall the application only
#
# Safe to run more than once: everything that is already present is reused, interrupted downloads resume,
# and existing configurations are never overwritten. AI models are NOT downloaded automatically.
set -Eeuo pipefail
cd "$(dirname "$0")"
SRC_DIR="$(pwd)"
# shellcheck source=scripts/lib.sh
. "$SRC_DIR/scripts/lib.sh"
[ -d "$SRC_DIR/app" ] || die "Run install.sh from the source folder (the one that contains app/)."

ACCEPT_LICENSES=0; SKIP_OLLAMA=0; SKIP_SDK=0; UPDATE=0
for a in "$@"; do
  case "$a" in
    --yes|-y) ASSUME_YES=1 ;;
    --accept-android-licenses) ACCEPT_LICENSES=1 ;;
    --skip-ollama) SKIP_OLLAMA=1 ;;
    --skip-sdk) SKIP_SDK=1 ;;
    --dry-run) DRY_RUN=1 ;;
    --update) UPDATE=1 ;;
    -h|--help) sed -n '2,20p' "$0"; exit 0 ;;
    *) die "Unknown option: $a (see --help)" ;;
  esac
done

refuse_root
[ "$(uname -s)" = "Linux" ] || die "$APP_NAME only supports Linux."
start_log install
trap 'fail "Installation stopped at line $LINENO. Fix the problem above and run ./install.sh again — it continues where it stopped."' ERR

printf '%s%s installer%s\n' "$C_BOLD" "$APP_NAME" "$C_RESET"
info "Source: $SRC_DIR · version $(cat VERSION 2>/dev/null || echo '?')"

# ---------------------------------------------------------------- 1. system
step "1/9 Checking this computer"
OS_ID="$(os_id)"; OS_VER="$(os_version)"; ARCH="$(uname -m)"
info "System: $(os_name) · $ARCH · $(ram_gb) GB RAM · $(free_gb "$HOME") GB free in $HOME"
case "$OS_ID:$OS_VER" in
  debian:12*|debian:13*) ok "Debian $OS_VER is an official target" ;;
  ubuntu:22.04|ubuntu:24.04|ubuntu:2[4-9].*) ok "Ubuntu $OS_VER is a supported target" ;;
  *) warn "$(os_name) is not an official target (Debian 12/13, Ubuntu 22.04/24.04+)."
     ask "Continue anyway?" n || exit 1 ;;
esac
have apt-get || die "apt-get not found: this installer needs a Debian-based system."
case "$ARCH" in
  x86_64) ok "x86_64: fully supported" ;;
  aarch64|arm64) warn "ARM64: the desktop app and AI work, but Google only publishes the Android build tools (aapt2) for x86_64 Linux. APK builds on ARM64 need an x86_64 emulation layer or community-built tools."
                 ask "Continue on ARM64?" y || exit 1 ;;
  *) die "Unsupported CPU architecture: $ARCH" ;;
esac
[ "$(ram_gb)" -ge 8 ] || warn "Less than 8 GB RAM: Gradle builds and local AI models will be slow or fail. 16 GB or more is recommended."
FREE="$(free_gb "$HOME")"
if [ "$FREE" -lt 15 ]; then
  warn "Only $FREE GB free in $HOME. The Android SDK, Gradle caches and the build need about 15 GB (AI models need more)."
  ask "Continue anyway?" n || exit 1
fi
if curl -fsS --max-time 10 -o /dev/null https://dl.google.com/ 2>/dev/null || curl -fsS --max-time 10 -o /dev/null https://deb.debian.org/ 2>/dev/null \
   || curl -fsS --max-time 10 -o /dev/null http://archive.ubuntu.com/ 2>/dev/null; then
  ok "Internet connection available"
elif [ "$DRY_RUN" = "1" ]; then
  warn "No internet connection detected (dry run: continuing)"
else
  die "No internet connection. The installation downloads packages, the Android SDK and Gradle once; afterwards apps can be built offline."
fi

# ---------------------------------------------------------------- 2. packages
step "2/9 System packages"
need_sudo
PKGS=(build-essential curl wget file git unzip zip ca-certificates pkg-config python3 libssl-dev
      libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libsoup-3.0-dev patchelf xdg-utils bubblewrap)
# tray support library name differs between releases; it is optional
if apt-cache show libayatana-appindicator3-dev >/dev/null 2>&1; then PKGS+=(libayatana-appindicator3-dev); fi
# OpenJDK: 17 where available, otherwise 21 (Debian 13 ships 21)
JDK_PKG=""
if ! java_home_detect >/dev/null; then
  if apt-cache show openjdk-17-jdk-headless >/dev/null 2>&1; then JDK_PKG=openjdk-17-jdk-headless
  else JDK_PKG=openjdk-21-jdk-headless; fi
  PKGS+=("$JDK_PKG")
fi
MISSING=()
for p in "${PKGS[@]}"; do dpkg -s "$p" >/dev/null 2>&1 || MISSING+=("$p"); done
if [ "${#MISSING[@]}" -gt 0 ]; then
  info "Installing: ${MISSING[*]}"
  run $SUDO apt-get update
  run $SUDO env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends "${MISSING[@]}"
else
  ok "All system packages are present"
fi
JAVA_HOME_DETECTED="$(java_home_detect || true)"
[ -n "$JAVA_HOME_DETECTED" ] || [ "$DRY_RUN" = "1" ] || die "No JDK found after installation."
ok "JDK: ${JAVA_HOME_DETECTED:-?}"

# ---------------------------------------------------------------- 3. Node.js
step "3/9 Node.js (for building the interface)"
NODE_BIN=""
if have node && version_ge "$(node -v | tr -d v)" "$MIN_NODE_MAJOR.0.0"; then
  NODE_BIN="$(command -v node)"; ok "Using system Node.js $(node -v)"
elif [ -x "$NODE_DIR/bin/node" ]; then
  NODE_BIN="$NODE_DIR/bin/node"; ok "Using Node.js $("$NODE_BIN" -v) in $NODE_DIR"
else
  case "$ARCH" in x86_64) NARCH=x64 ;; *) NARCH=arm64 ;; esac
  info "Downloading the official Node.js LTS (MIT licence) into $NODE_DIR (no root needed)"
  if [ "$DRY_RUN" != "1" ]; then
    NODE_VER="$(curl -fsS https://nodejs.org/dist/index.json | python3 -c 'import json,sys; print(next(r["version"] for r in json.load(sys.stdin) if r["lts"]))')"
    TMP="$DATA_DIR/downloads"; mkdir -p "$TMP"
    download "https://nodejs.org/dist/$NODE_VER/node-$NODE_VER-linux-$NARCH.tar.xz" "$TMP/node.tar.xz"
    curl -fsS "https://nodejs.org/dist/$NODE_VER/SHASUMS256.txt" | grep " node-$NODE_VER-linux-$NARCH.tar.xz\$" | awk '{print $1"  '"$TMP"'/node.tar.xz"}' | sha256sum -c - \
      || die "Node.js checksum mismatch — download corrupted. Run the installer again."
    rm -rf "$NODE_DIR" && mkdir -p "$NODE_DIR"
    tar -xJf "$TMP/node.tar.xz" -C "$NODE_DIR" --strip-components=1
    rm -f "$TMP/node.tar.xz"
  fi
  NODE_BIN="$NODE_DIR/bin/node"; ok "Node.js installed"
fi
NODE_PATH_DIR="$(dirname "${NODE_BIN:-/usr/bin/node}")"
export PATH="$NODE_PATH_DIR:$PATH"

# ---------------------------------------------------------------- 4. Rust
step "4/9 Rust (for building the application)"
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
if have cargo && have rustc && version_ge "$(rustc --version | awk '{print $2}')" "$MIN_RUST"; then
  ok "Using Rust $(rustc --version | awk '{print $2}')"
else
  info "Installing Rust with rustup (MIT/Apache-2.0) into ~/.cargo (no root needed)"
  if [ "$DRY_RUN" != "1" ]; then
    curl --proto '=https' --tlsv1.2 -fsSL https://sh.rustup.rs | sh -s -- -y --profile minimal --no-modify-path
    . "$HOME/.cargo/env"
  fi
  ok "Rust installed"
fi

# ---------------------------------------------------------------- 5. Android SDK
step "5/9 Android SDK"
if [ "$SKIP_SDK" = "1" ] || { [ "$UPDATE" = "1" ] && [ -x "$(sdkmanager_bin)" ]; }; then
  info "Skipping the Android SDK step"
else
  mkdir -p "$SDK_DIR"
  if [ ! -x "$(sdkmanager_bin)" ]; then
    info "Downloading the Android SDK command-line tools from Google."
    info "Note: Google's Android SDK binaries are not free software; they are the one proprietary component, needed to build APKs."
    if [ "$DRY_RUN" != "1" ]; then
      # Find the current archive and its SHA-1 in Google's own repository manifest (no hard-coded checksum).
      read -r CT_URL CT_SHA1 < <(curl -fsS https://dl.google.com/android/repository/repository2-3.xml | python3 -c '
import sys, xml.etree.ElementTree as ET
root = ET.fromstring(sys.stdin.read())
for p in root.iter():
    if p.tag.endswith("remotePackage") and p.get("path") == "cmdline-tools;latest":
        for a in p.iter():
            if a.tag.endswith("archive"):
                host = next((x.text for x in a.iter() if x.tag.endswith("host-os")), "")
                if host == "linux":
                    url = next(x.text for x in a.iter() if x.tag.endswith("url"))
                    sha = next(x.text for x in a.iter() if x.tag.endswith("checksum"))
                    print(url, sha); sys.exit(0)
sys.exit(1)') || die "Could not read Google's SDK repository manifest."
      TMP="$DATA_DIR/downloads"; mkdir -p "$TMP"
      download "https://dl.google.com/android/repository/$CT_URL" "$TMP/cmdline-tools.zip"
      echo "$CT_SHA1  $TMP/cmdline-tools.zip" | sha1sum -c - >/dev/null || { rm -f "$TMP/cmdline-tools.zip"; die "Checksum mismatch for the SDK tools; run the installer again."; }
      rm -rf "$SDK_DIR/cmdline-tools/latest" "$TMP/ct" && mkdir -p "$TMP/ct" "$SDK_DIR/cmdline-tools"
      unzip -q "$TMP/cmdline-tools.zip" -d "$TMP/ct"
      mv "$TMP/ct/cmdline-tools" "$SDK_DIR/cmdline-tools/latest"
      rm -rf "$TMP/ct" "$TMP/cmdline-tools.zip"
    fi
    ok "Command-line tools installed in $SDK_DIR"
  else
    ok "Command-line tools already installed"
  fi
  export JAVA_HOME="$JAVA_HOME_DETECTED" ANDROID_HOME="$SDK_DIR" ANDROID_SDK_ROOT="$SDK_DIR"
  if [ ! -f "$SDK_DIR/licenses/android-sdk-license" ]; then
    echo
    info "${C_BOLD}The Android SDK components are licensed by Google under the Android Software Development Kit License Agreement.${C_RESET}"
    info "You must accept it to build APKs. The full text follows (sdkmanager shows it)."
    if [ "$DRY_RUN" = "1" ]; then
      info "[dry-run] would show the licences with sdkmanager --licenses and ask you to accept them"
    elif [ "$ACCEPT_LICENSES" = "1" ]; then
      run bash -c "yes | '$(sdkmanager_bin)' --sdk_root='$SDK_DIR' --licenses >/dev/null"
    elif [ -t 0 ] && [ "$ASSUME_YES" != "1" ]; then
      run "$(sdkmanager_bin)" --sdk_root="$SDK_DIR" --licenses
    else
      die "The Android SDK licences must be accepted. Run ./install.sh interactively, or with --accept-android-licenses if you have read them."
    fi
  else
    ok "Android SDK licences already accepted"
  fi
  NEED=()
  [ -d "$SDK_DIR/platform-tools" ] || NEED+=("platform-tools")
  [ -d "$SDK_DIR/platforms/$ANDROID_PLATFORM" ] || NEED+=("platforms;$ANDROID_PLATFORM")
  [ -x "$SDK_DIR/build-tools/$BUILD_TOOLS/aapt2" ] || NEED+=("build-tools;$BUILD_TOOLS")
  if [ "${#NEED[@]}" -gt 0 ]; then
    info "Installing SDK components: ${NEED[*]}"
    run "$(sdkmanager_bin)" --sdk_root="$SDK_DIR" "${NEED[@]}"
  fi
  ok "SDK: platform-tools, $ANDROID_PLATFORM, build-tools $BUILD_TOOLS"
fi

# ---------------------------------------------------------------- 6. Gradle wrapper template
step "6/9 Gradle wrapper template (no global Gradle needed)"
if [ -x "$WRAPPER_TEMPLATE/gradlew" ] && [ -f "$WRAPPER_TEMPLATE/gradle/wrapper/gradle-wrapper.jar" ]; then
  ok "Wrapper template present"
elif [ "$DRY_RUN" = "1" ]; then
  info "[dry-run] would prepare the Gradle $GRADLE_VERSION wrapper template"
else
  GZ="$DATA_DIR/downloads/gradle-$GRADLE_VERSION-bin.zip"
  download "https://services.gradle.org/distributions/gradle-$GRADLE_VERSION-bin.zip" "$GZ"
  EXPECTED="$(curl -fsSL "https://services.gradle.org/distributions/gradle-$GRADLE_VERSION-bin.zip.sha256")"
  echo "$EXPECTED  $GZ" | sha256sum -c - >/dev/null || { rm -f "$GZ"; die "Gradle checksum mismatch; run the installer again."; }
  rm -rf "$GRADLE_HOME_DIR" && mkdir -p "$GRADLE_HOME_DIR"
  unzip -q "$GZ" -d "$GRADLE_HOME_DIR"
  rm -rf "$WRAPPER_TEMPLATE" && mkdir -p "$WRAPPER_TEMPLATE"
  echo 'rootProject.name = "wrapper-template"' > "$WRAPPER_TEMPLATE/settings.gradle.kts"
  ( cd "$WRAPPER_TEMPLATE" && JAVA_HOME="$JAVA_HOME_DETECTED" "$GRADLE_HOME_DIR/gradle-$GRADLE_VERSION/bin/gradle" wrapper --gradle-version "$GRADLE_VERSION" --distribution-type bin --no-daemon -q )
  rm -f "$WRAPPER_TEMPLATE/settings.gradle.kts"; rm -rf "$WRAPPER_TEMPLATE/.gradle"
  # The bootstrap Gradle is only used to create the wrapper.
  rm -rf "$GRADLE_HOME_DIR"
  ok "Wrapper template created (Gradle $GRADLE_VERSION, Apache-2.0)"
fi

# ---------------------------------------------------------------- 7. Ollama
step "7/9 Ollama (local AI runtime, MIT)"
if [ "$SKIP_OLLAMA" = "1" ] || [ "$UPDATE" = "1" ]; then
  info "Skipping Ollama"
elif have ollama; then
  ok "Ollama $(ollama --version 2>/dev/null | awk '{print $NF}') already installed"
else
  info "Installing Ollama with its official installer"
  run bash -c "curl -fsSL https://ollama.com/install.sh | sh"
fi
if [ "$SKIP_OLLAMA" != "1" ] && [ "$UPDATE" != "1" ] && have ollama && systemctl list-unit-files 2>/dev/null | grep -q '^ollama.service'; then
  DROPIN=/etc/systemd/system/ollama.service.d/local-android-studio.conf
  if [ ! -f "$DROPIN" ] && [ -z "$(ls -A /etc/systemd/system/ollama.service.d 2>/dev/null)" ]; then
    # Only add our settings when there is no existing Ollama configuration: never overwrite yours.
    run $SUDO mkdir -p /etc/systemd/system/ollama.service.d
    run $SUDO tee "$DROPIN" >/dev/null <<'EOF'
[Service]
# Added by Local Android Studio: only reachable from this computer, keep the model loaded between stages.
Environment="OLLAMA_HOST=127.0.0.1:11434"
Environment="OLLAMA_KEEP_ALIVE=30m"
EOF
    run $SUDO systemctl daemon-reload
    run $SUDO systemctl restart ollama || true
  fi
  run $SUDO systemctl enable --now ollama >/dev/null 2>&1 || true
fi
info "No AI model is downloaded automatically. After installation, choose one under 'AI Models' (a suggestion based on your RAM is shown)."

# ---------------------------------------------------------------- 8. build + install the app
step "8/9 Building $APP_NAME"
if [ "$DRY_RUN" = "1" ]; then
  info "[dry-run] npm ci && tauri build --no-bundle, then install into $OPT_DIR"
else
  ( cd "$SRC_DIR/app" && npm ci --no-audit --no-fund && npx tauri build --no-bundle )
  BIN="$SRC_DIR/app/src-tauri/target/release/$APP_ID"
  [ -x "$BIN" ] || die "The build did not produce $BIN"
  info "Installing into $OPT_DIR"
  if [ -d "$OPT_DIR" ]; then $SUDO rm -rf "$OPT_DIR.previous"; $SUDO cp -a "$OPT_DIR" "$OPT_DIR.previous"; fi
  $SUDO mkdir -p "$OPT_DIR/bin" "$OPT_DIR/share" "$OPT_DIR/scripts"
  $SUDO install -m 0755 "$BIN" "$OPT_DIR/bin/$APP_ID"
  $SUDO install -m 0644 "$SRC_DIR/app/src-tauri/icons/icon.png" "$OPT_DIR/share/icon.png"
  $SUDO install -m 0644 "$SRC_DIR/app/src-tauri/icons/icon.svg" "$OPT_DIR/share/icon.svg"
  $SUDO install -m 0644 "$SRC_DIR/VERSION" "$SRC_DIR/LICENSE" "$SRC_DIR/README.md" "$OPT_DIR/share/"
  for s in uninstall.sh update.sh setup-check.sh; do $SUDO install -m 0755 "$SRC_DIR/$s" "$OPT_DIR/scripts/$s"; done
  $SUDO install -m 0644 "$SRC_DIR/scripts/lib.sh" "$OPT_DIR/scripts/lib.sh"
  $SUDO rm -rf "$OPT_DIR.previous"
  # terminal command: a small launcher that sets JAVA_HOME / ANDROID_HOME for the app
  $SUDO tee "$OPT_DIR/bin/launch" >/dev/null <<EOF
#!/bin/sh
# Launcher for $APP_NAME. Refuses to run as root.
if [ "\$(id -u)" -eq 0 ]; then echo "Do not run $APP_NAME as root." >&2; exit 1; fi
export ANDROID_HOME="\${ANDROID_HOME:-$SDK_DIR}"
export JAVA_HOME="\${JAVA_HOME:-$JAVA_HOME_DETECTED}"
exec "$OPT_DIR/bin/$APP_ID" "\$@"
EOF
  $SUDO chmod 0755 "$OPT_DIR/bin/launch"
  $SUDO ln -sfn "$OPT_DIR/bin/launch" "$BIN_LINK"
  ok "Installed: $BIN_LINK -> $OPT_DIR"
fi

# ---------------------------------------------------------------- 9. desktop integration + folders
step "9/9 Desktop integration"
mkdir -p "$CONFIG_DIR" "$DATA_DIR" "$PROJECTS_DIR" "$BUILDS_DIR"
chmod 700 "$CONFIG_DIR"
DESKTOP_FILE="[Desktop Entry]
Type=Application
Name=$APP_NAME
GenericName=Android App Generator
Comment=Describe an Android app and get a real APK, built with local AI
Exec=$BIN_LINK
Icon=$APP_ID
Terminal=false
Categories=Development;IDE;
Keywords=android;apk;ai;kotlin;compose;
StartupWMClass=local-android-studio"
if [ "$DRY_RUN" != "1" ]; then
  mkdir -p "$HOME/.local/share/applications" "$HOME/.local/share/icons/hicolor/512x512/apps" "$HOME/.local/share/icons/hicolor/scalable/apps"
  install -m 0644 "$SRC_DIR/app/src-tauri/icons/icon.png" "$HOME/.local/share/icons/hicolor/512x512/apps/$APP_ID.png"
  install -m 0644 "$SRC_DIR/app/src-tauri/icons/icon.svg" "$HOME/.local/share/icons/hicolor/scalable/apps/$APP_ID.svg"
  printf '%s\n' "$DESKTOP_FILE" > "$HOME/.local/share/applications/$APP_ID.desktop"
  have update-desktop-database && update-desktop-database "$HOME/.local/share/applications" 2>/dev/null || true
  have gtk-update-icon-cache && gtk-update-icon-cache -q "$HOME/.local/share/icons/hicolor" 2>/dev/null || true
  DESKTOP="$(xdg-user-dir DESKTOP 2>/dev/null || echo "$HOME/Desktop")"
  if [ -d "$DESKTOP" ]; then
    printf '%s\n' "$DESKTOP_FILE" > "$DESKTOP/$APP_ID.desktop"
    chmod +x "$DESKTOP/$APP_ID.desktop"
    gio set "$DESKTOP/$APP_ID.desktop" metadata::trusted true 2>/dev/null || true
  fi
  # Remember where the source is, for update.sh. Existing settings are never overwritten.
  printf '{\n  "source_dir": "%s",\n  "version": "%s",\n  "installed": "%s",\n  "sdk_dir": "%s",\n  "java_home": "%s"\n}\n' \
    "$SRC_DIR" "$(cat VERSION)" "$(date -Iseconds)" "$SDK_DIR" "$JAVA_HOME_DETECTED" > "$CONFIG_DIR/install.json"
fi
ok "Menu entry, desktop launcher and icon created"

# ---------------------------------------------------------------- verification
step "Verifying the installation"
trap - ERR
if [ "$DRY_RUN" = "1" ]; then
  info "[dry-run] would run ./setup-check.sh"
  exit 0
fi
if "$SRC_DIR/setup-check.sh" --after-install; then
  printf '\n%s%s is installed.%s\n' "$C_GREEN$C_BOLD" "$APP_NAME" "$C_RESET"
  info "Start it from the applications menu, the desktop icon, or with:  local-android-studio"
  info "Next: open 'AI Models' and download or select a local model."
else
  printf '\n%sThe installation finished, but some checks failed (see above).%s\n' "$C_RED$C_BOLD" "$C_RESET"
  info "Fix the listed problems and run ./setup-check.sh again, or run ./install.sh again."
  exit 1
fi
