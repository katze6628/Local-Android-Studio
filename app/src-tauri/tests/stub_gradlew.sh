#!/usr/bin/env bash
# Test double for ./gradlew used ONLY by tests/pipeline_e2e.rs, to exercise the orchestration
# (error parsing, AI fix loop, validation honesty) where no Android SDK is available.
# It behaves like the Kotlin compiler for one specific error: any screen file that still calls
# `UndefinedThing()` fails with a real-format compiler message. Otherwise it writes a minimal
# ZIP-shaped "APK" — which the real validator must NOT accept as verified (no aapt2/apksigner).
set -u
cd "$(dirname "$0")"
echo "> Task :app:compileDebugKotlin"
fail=0
while IFS= read -r f; do
  ln="$(grep -n 'UndefinedThing' "$f" | head -n1 | cut -d: -f1)"
  if [ -n "$ln" ]; then
    echo "e: file://$(pwd)/$f:$ln:5 Unresolved reference 'UndefinedThing'."
    fail=1
  fi
done < <(find app/src/main/java -name '*Screen.kt' | sort)
if [ "$fail" = 1 ]; then
  printf '\n> Task :app:compileDebugKotlin FAILED\n\nFAILURE: Build failed with an exception.\n\n* What went wrong:\nExecution failed for task '"'"':app:compileDebugKotlin'"'"'.\n> Compilation error. See log for more details\n\n* Try:\n> Run with --stacktrace\n\nBUILD FAILED in 3s\n'
  exit 1
fi
mkdir -p app/build/outputs/apk/debug
python3 - <<'EOF'
import zipfile
with zipfile.ZipFile("app/build/outputs/apk/debug/app-debug.apk", "w") as z:
    z.writestr("AndroidManifest.xml", b"\x03\x00\x08\x00" + b"\x00" * 60)
    z.writestr("classes.dex", b"dex\n035\x00" + b"\x00" * 100)
    z.writestr("resources.arsc", b"\x02\x00\x0c\x00" + b"\x00" * 40)
EOF
echo "> Task :app:assembleDebug"
echo "BUILD SUCCESSFUL in 4s"
exit 0
