#!/usr/bin/env bash
# Verifies that a generated app is reproducible: building the same source twice, from different folders,
# produces the same APK (apart from the signature). This lets anyone check that an APK really matches the
# source it claims to come from — important for a privacy tool.
set -euo pipefail

BIN="app/src-tauri/target/release/local-android-studio"
TEMPLATE="${1:-todo}"
export LAS_QUIET=1

echo "::group::First build ($TEMPLATE)"
"$BIN" cli template "$TEMPLATE" --name "Repro" --package "com.localandroidstudio.repro" >/dev/null
proj="$HOME/AndroidProjects/Repro"
apk1="$(find "$proj/app/build/outputs/apk/debug" -name '*.apk' | head -n1)"
[ -n "$apk1" ] || { echo "no first APK"; exit 1; }
echo "::endgroup::"

echo "::group::Second build from a different folder"
proj2="/tmp/repro-second"
rm -rf "$proj2"
cp -a "$proj" "$proj2"
rm -rf "$proj2/app/build" "$proj2/build" "$proj2/.gradle"
( cd "$proj2" && ./gradlew --offline assembleDebug --console=plain -q ) || ( cd "$proj2" && ./gradlew assembleDebug --console=plain -q )
apk2="$(find "$proj2/app/build/outputs/apk/debug" -name '*.apk' | head -n1)"
[ -n "$apk2" ] || { echo "no second APK"; exit 1; }
echo "::endgroup::"

echo "::group::Compare (ignoring the signature)"
cmp_dir="/tmp/repro-cmp"
rm -rf "$cmp_dir"; mkdir -p "$cmp_dir/a" "$cmp_dir/b"
( cd "$cmp_dir/a" && unzip -qo "$apk1" && rm -rf META-INF )
( cd "$cmp_dir/b" && unzip -qo "$apk2" && rm -rf META-INF )
if diff -r "$cmp_dir/a" "$cmp_dir/b" > "$cmp_dir/diff.txt" 2>&1; then
  echo "REPRODUCIBLE: the two builds are byte-for-byte identical (apart from the signature)."
  echo "SHA-256 (unsigned contents):"
  ( cd "$cmp_dir/a" && find . -type f | sort | xargs sha256sum | sha256sum )
  echo "::endgroup::"
  exit 0
else
  echo "NOT REPRODUCIBLE — differences:"
  head -40 "$cmp_dir/diff.txt"
  echo "::endgroup::"
  exit 1
fi
