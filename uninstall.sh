#!/usr/bin/env bash
# Removes Local Android Studio. It asks before everything that touches your data; the answer in [brackets]
# is what happens when you just press Enter. By default your projects, APKs, AI models, the Android SDK and
# your settings/signing keys are KEPT. Nothing is ever deleted silently.
#
#   ./uninstall.sh            (or: /opt/local-android-studio/scripts/uninstall.sh)
#   ./uninstall.sh --yes      remove only the application; keep all data (all defaults)
set -uo pipefail
DIR="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=scripts/lib.sh
if [ -f "$DIR/scripts/lib.sh" ]; then . "$DIR/scripts/lib.sh"; else . "$DIR/lib.sh"; fi
for a in "$@"; do case "$a" in --yes|-y) ASSUME_YES=1 ;; --dry-run) DRY_RUN=1 ;; -h|--help) sed -n '2,8p' "$0"; exit 0 ;; esac; done
refuse_root

printf '%s%s uninstaller%s\n' "$C_BOLD" "$APP_NAME" "$C_RESET"
ask "Remove $APP_NAME from this computer?" "$([ "$ASSUME_YES" = 1 ] && echo y || echo n)" || { echo "Nothing was changed."; exit 0; }
need_sudo

step "Removing the application"
pkill -f "$OPT_DIR/bin/$APP_ID" 2>/dev/null || true
[ -L "$BIN_LINK" ] && run $SUDO rm -f "$BIN_LINK"
[ -d "$OPT_DIR" ] && run $SUDO rm -rf "$OPT_DIR" "$OPT_DIR.previous"
run rm -f "$HOME/.local/share/applications/$APP_ID.desktop" \
         "$HOME/.local/share/icons/hicolor/512x512/apps/$APP_ID.png" \
         "$HOME/.local/share/icons/hicolor/scalable/apps/$APP_ID.svg"
DESKTOP="$(xdg-user-dir DESKTOP 2>/dev/null || echo "$HOME/Desktop")"
run rm -f "$DESKTOP/$APP_ID.desktop"
ok "Application, terminal command, menu entry and desktop launcher removed"

step "Your data (kept unless you say otherwise)"
if [ -d "$PROJECTS_DIR" ]; then
  n="$(find "$PROJECTS_DIR" -mindepth 1 -maxdepth 1 -type d ! -name Builds 2>/dev/null | wc -l)"
  if ask "Delete your $n Android project(s) in $PROJECTS_DIR (source code)? This cannot be undone." n; then
    run find "$PROJECTS_DIR" -mindepth 1 -maxdepth 1 ! -name Builds -exec rm -rf {} +; ok "Projects deleted"
  else ok "Projects kept: $PROJECTS_DIR"; fi
fi
if [ -d "$BUILDS_DIR" ]; then
  if ask "Delete all generated APKs in $BUILDS_DIR? This cannot be undone." n; then run rm -rf "$BUILDS_DIR"; ok "APKs deleted"
  else ok "APKs kept: $BUILDS_DIR"; fi
fi
if [ -d "$CONFIG_DIR" ]; then
  if [ -d "$CONFIG_DIR/signing" ] && [ -n "$(ls -A "$CONFIG_DIR/signing" 2>/dev/null)" ]; then
    warn "Your settings folder contains RELEASE SIGNING KEYS. Without them you can never publish updates of those apps."
  fi
  if ask "Delete your settings and signing keys ($CONFIG_DIR)?" n; then run rm -rf "$CONFIG_DIR"; ok "Settings deleted"
  else ok "Settings and signing keys kept: $CONFIG_DIR"; fi
fi
if [ -d "$DATA_DIR" ]; then
  if ask "Delete the application data (project list, logs, Gradle wrapper template, Node.js copy) in $DATA_DIR?" n; then run rm -rf "$DATA_DIR"; ok "Application data deleted"
  else ok "Application data kept: $DATA_DIR"; fi
fi

step "Shared tools (other programs may use them)"
if [ -d "$SDK_DIR" ]; then
  if ask "Delete the Android SDK in $SDK_DIR (Android Studio and other tools may use it)?" n; then run rm -rf "$SDK_DIR"; ok "Android SDK deleted"
  else ok "Android SDK kept"; fi
fi
if have ollama; then
  models="$(ollama list 2>/dev/null | awk 'NR>1 {print $1}')"
  if [ -n "$models" ]; then
    info "Installed AI models:"; ollama list 2>/dev/null | awk 'NR>1 {print "      " $1 "  (" $3 " " $4 ")"}'
    if ask "Delete these AI models?" n; then for m in $models; do run ollama rm "$m" >/dev/null && ok "Deleted $m"; done
    else ok "AI models kept"; fi
  fi
  DROPIN=/etc/systemd/system/ollama.service.d/local-android-studio.conf
  if [ -f "$DROPIN" ] && ask "Remove the Ollama settings added by $APP_NAME (localhost only, keep-alive)?" y; then
    run $SUDO rm -f "$DROPIN"; run $SUDO rmdir /etc/systemd/system/ollama.service.d 2>/dev/null || true
    run $SUDO systemctl daemon-reload; run $SUDO systemctl restart ollama 2>/dev/null || true; ok "Removed"
  fi
  info "Ollama itself is kept (other programs may use it). To remove it, see https://github.com/ollama/ollama/blob/main/docs/linux.md#uninstall"
fi
info "System packages (JDK, build tools, WebKitGTK), Rust (~/.cargo) and Node.js are kept; remove them with apt / rustup self uninstall if you no longer need them."
printf '\n%s%s has been removed.%s\n' "$C_GREEN$C_BOLD" "$APP_NAME" "$C_RESET"
