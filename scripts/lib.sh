#!/usr/bin/env bash
# Shared helpers for install.sh, update.sh, uninstall.sh and setup-check.sh.
# shellcheck disable=SC2034  # variables are used by the scripts that source this file

APP_ID="local-android-studio"
APP_NAME="Local Android Studio"
OPT_DIR="${LAS_OPT_DIR:-/opt/local-android-studio}"
BIN_LINK="${LAS_BIN_LINK:-/usr/local/bin/local-android-studio}"
CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/$APP_ID"
DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/$APP_ID"
LOG_DIR="$DATA_DIR/logs"
PROJECTS_DIR="$HOME/AndroidProjects"
BUILDS_DIR="$PROJECTS_DIR/Builds"
SDK_DIR="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}}"
WRAPPER_TEMPLATE="$DATA_DIR/gradle-wrapper-template"
GRADLE_HOME_DIR="$DATA_DIR/gradle"
NODE_DIR="$DATA_DIR/node"

# Keep these in sync with app/src-tauri/src/android/versions.rs
GRADLE_VERSION="8.11.1"
ANDROID_PLATFORM="android-35"
BUILD_TOOLS="35.0.0"
MIN_NODE_MAJOR=18
MIN_RUST="1.77"

ASSUME_YES="${ASSUME_YES:-0}"
DRY_RUN="${DRY_RUN:-0}"

if [ -t 1 ]; then
  C_RESET=$'\e[0m'; C_BOLD=$'\e[1m'; C_GREEN=$'\e[32m'; C_RED=$'\e[31m'; C_YELLOW=$'\e[33m'; C_BLUE=$'\e[34m'; C_DIM=$'\e[2m'
else
  C_RESET=""; C_BOLD=""; C_GREEN=""; C_RED=""; C_YELLOW=""; C_BLUE=""; C_DIM=""
fi

step()  { printf '\n%s==> %s%s\n' "$C_BOLD$C_BLUE" "$*" "$C_RESET"; }
info()  { printf '    %s\n' "$*"; }
ok()    { printf '    %s✓%s %s\n' "$C_GREEN" "$C_RESET" "$*"; }
warn()  { printf '    %s!%s %s\n' "$C_YELLOW" "$C_RESET" "$*"; }
fail()  { printf '    %s✗%s %s\n' "$C_RED" "$C_RESET" "$*"; }
die()   { printf '\n%sError:%s %s\n' "$C_RED$C_BOLD" "$C_RESET" "$*" >&2; exit 1; }

have() { command -v "$1" >/dev/null 2>&1; }

# ask "question" default(y/n) -> 0 for yes. Non-interactive (--yes) answers the default... except
# when the caller passes "force-default" as third argument, the default is always used without asking.
ask() {
  local answer hint="[y/N]"
  [ "$2" = "y" ] && hint="[Y/n]"
  if [ "$ASSUME_YES" = "1" ] || [ ! -t 0 ]; then
    answer="$2"
  else
    read -r -p "    $1 $hint " answer || answer=""
    answer="${answer:-$2}"
  fi
  case "$answer" in [yY]|[yY][eE][sS]|[jJ]|[jJ][aA]) return 0 ;; *) return 1 ;; esac
}

# run a command, or only print it in --dry-run mode
run() {
  if [ "$DRY_RUN" = "1" ]; then
    printf '    %s[dry-run]%s %s\n' "$C_DIM" "$C_RESET" "$*"
    return 0
  fi
  "$@"
}

# sudo only where needed; never when already root (the scripts refuse to run as root anyway)
SUDO=""
need_sudo() {
  if [ "$(id -u)" -ne 0 ]; then
    have sudo || die "sudo is needed for system packages. Install sudo or run the apt commands yourself."
    SUDO="sudo"
  fi
}

refuse_root() {
  if [ "$(id -u)" -eq 0 ] && [ "${LAS_ALLOW_ROOT:-0}" != "1" ]; then
    die "Do not run this script as root or with sudo. Run it as your normal user: ./$(basename "$0")
       It asks for your password only for the steps that need it (system packages, /opt)."
  fi
}

start_log() {
  mkdir -p "$LOG_DIR"
  LOG_FILE="$LOG_DIR/$1-$(date +%Y%m%d-%H%M%S).log"
  # Everything is logged; passwords are never echoed by these scripts.
  exec > >(tee -a "$LOG_FILE") 2>&1
  info "Log file: $LOG_FILE"
}

os_id()      { . /etc/os-release 2>/dev/null; echo "${ID:-unknown}"; }
os_version() { . /etc/os-release 2>/dev/null; echo "${VERSION_ID:-}"; }
os_name()    { . /etc/os-release 2>/dev/null; echo "${PRETTY_NAME:-unknown}"; }

ram_gb()  { awk '/MemTotal/ {printf "%d", $2/1024/1024}' /proc/meminfo; }
free_gb() { local d="$1"; while [ ! -d "$d" ]; do d="$(dirname "$d")"; done; df -Pk "$d" | awk 'NR==2 {printf "%d", $4/1024/1024}'; }

# version_ge 1.80.1 1.77 -> true
version_ge() { [ "$(printf '%s\n%s\n' "$2" "$1" | sort -V | head -n1)" = "$2" ]; }

# Download with resume support: url target
download() {
  local url="$1" target="$2"
  mkdir -p "$(dirname "$target")"
  if [ "$DRY_RUN" = "1" ]; then info "[dry-run] download $url"; return 0; fi
  curl -fL --retry 3 --retry-delay 2 -C - -o "$target.part" "$url" || { rm -f "$target.part"; curl -fL --retry 3 -o "$target.part" "$url"; }
  mv "$target.part" "$target"
}

java_home_detect() {
  local j
  for j in /usr/lib/jvm/java-17-openjdk-* /usr/lib/jvm/java-21-openjdk-* /usr/lib/jvm/*; do
    [ -x "$j/bin/javac" ] && { echo "$j"; return 0; }
  done
  if have javac; then dirname "$(dirname "$(readlink -f "$(command -v javac)")")"; return 0; fi
  return 1
}

sdkmanager_bin() { echo "$SDK_DIR/cmdline-tools/latest/bin/sdkmanager"; }
