#!/usr/bin/env bash
# Updates Local Android Studio to the newest version from its git repository and reinstalls it.
#
#   ./update.sh            (or: /opt/local-android-studio/scripts/update.sh)
#
# Preserved, never touched: your projects (~/AndroidProjects), generated APKs (~/AndroidProjects/Builds),
# AI settings and all other settings (~/.config/local-android-studio), signing keys
# (~/.config/local-android-studio/signing), installed AI models (Ollama) and the Android SDK.
set -Eeuo pipefail
DIR="$(cd "$(dirname "$0")" && pwd)"
# shellcheck source=scripts/lib.sh
if [ -f "$DIR/scripts/lib.sh" ]; then . "$DIR/scripts/lib.sh"; else . "$DIR/lib.sh"; fi
for a in "$@"; do case "$a" in --yes|-y) ASSUME_YES=1 ;; --dry-run) DRY_RUN=1 ;; -h|--help) sed -n '2,9p' "$0"; exit 0 ;; esac; done
refuse_root
start_log update

SRC=""
if [ -d "$DIR/app" ] && [ -f "$DIR/install.sh" ]; then SRC="$DIR"
elif [ -f "$CONFIG_DIR/install.json" ]; then SRC="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["source_dir"])' "$CONFIG_DIR/install.json" 2>/dev/null || true)"; fi
[ -n "$SRC" ] && [ -f "$SRC/install.sh" ] || die "Cannot find the source folder. Clone the repository again and run ./install.sh there."

step "Updating from $SRC"
OLD="$(cat "$SRC/VERSION" 2>/dev/null || echo '?')"
if [ -d "$SRC/.git" ]; then
  if [ -n "$(git -C "$SRC" status --porcelain --untracked-files=no)" ]; then
    warn "The source folder has local changes; they are kept and the update is applied on top (git pull --ff-only)."
  fi
  run git -C "$SRC" pull --ff-only || die "git pull failed (local commits?). Resolve it in $SRC and run update.sh again."
else
  warn "$SRC is not a git checkout: rebuilding the current source without downloading a new version."
fi
NEW="$(cat "$SRC/VERSION" 2>/dev/null || echo '?')"
info "Version $OLD → $NEW"

# Snapshot of what must survive, to verify afterwards.
count() { find "$1" -type f 2>/dev/null | wc -l; }
P_BEFORE="$(count "$PROJECTS_DIR")"; C_BEFORE="$(count "$CONFIG_DIR")"

args=(--update)
[ "$ASSUME_YES" = "1" ] && args+=(--yes)
[ "$DRY_RUN" = "1" ] && args+=(--dry-run)
"$SRC/install.sh" "${args[@]}"

P_AFTER="$(count "$PROJECTS_DIR")"; C_AFTER="$(count "$CONFIG_DIR")"
if [ "$P_AFTER" -lt "$P_BEFORE" ] || [ "$C_AFTER" -lt "$C_BEFORE" ]; then
  die "Files in your projects or settings decreased during the update ($P_BEFORE→$P_AFTER, $C_BEFORE→$C_AFTER). Please report this."
fi
ok "Projects, APKs, settings and signing keys preserved ($P_AFTER project files, $C_AFTER config files)"
printf '\n%sUpdated to %s.%s\n' "$C_GREEN$C_BOLD" "$NEW" "$C_RESET"
