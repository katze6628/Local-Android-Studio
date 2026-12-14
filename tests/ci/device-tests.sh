#!/usr/bin/env bash
# Runs on an Android emulator in CI, for every generated project in ~/AndroidProjects:
#   1. install the delivered APK, start it, check it is still running after 5 s
#   2. drive it with 500 random events (monkey) and fail on any crash or ANR
#   3. run the generated instrumented tests (UI test of the navigation; data survives an app restart),
#      when the project's configuration includes UI tests
set -u
results=()
fail=0
for proj in "$HOME"/AndroidProjects/*/; do
  name="$(basename "$proj")"
  [ "$name" = "Builds" ] && continue
  [ -f "$proj/.las/spec.json" ] || continue
  pkg="$(python3 -c 'import json,sys; print(json.load(open(sys.argv[1]))["package"])' "$proj/.las/spec.json")"
  apk="$(find "$HOME/AndroidProjects/Builds/$name/" -maxdepth 1 -name "*-debug.apk" 2>/dev/null | head -n1)"
  echo "::group::$name ($pkg)"
  status="ok"
  if [ -z "$apk" ]; then echo "no APK"; status="no-apk"; fail=1; echo "::endgroup::"; results+=("$name: $status"); continue; fi
  adb install -r "$apk" >/dev/null || { status="install-failed"; }
  if [ "$status" = ok ]; then
    adb logcat -c
    adb shell monkey -p "$pkg" -c android.intent.category.LAUNCHER 1 >/dev/null 2>&1
    sleep 5
    if [ -z "$(adb shell pidof "$pkg" | tr -d '\r')" ]; then status="not-running-after-start"; fi
  fi
  if [ "$status" = ok ]; then
    out="$(adb shell monkey -p "$pkg" --pct-syskeys 0 --pct-appswitch 0 --throttle 40 -s 42 -v 500 2>&1)"
    if echo "$out" | grep -qE "// CRASH|// NOT RESPONDING|Monkey aborted"; then
      status="crash-during-random-input"
      echo "$out" | grep -A20 -E "// CRASH|NOT RESPONDING" | head -40
      adb logcat -d -b crash | tail -40
    fi
  fi
  if [ "$status" = ok ] && [ ! -d "$proj/app/src/androidTest" ]; then
    echo "no UI tests in this configuration"
  elif [ "$status" = ok ]; then
    # Maven Central sometimes rate-limits CI machines (HTTP 429) while test libraries are downloaded:
    # retry such download failures. A genuine test failure is retried at most once, because UI tests
    # on a loaded emulator are occasionally flaky (lifecycle/timing); a real failure fails both times.
    dep_tries=0
    flaky_retry=0
    while :; do
      # start from a clean app: random input may have set an app-lock PIN, and a retry must be clean
      adb shell pm clear "$pkg" >/dev/null 2>&1 || true
      if (cd "$proj" && ./gradlew connectedDebugAndroidTest --console=plain -q > /tmp/at.log 2>&1); then status="ok"; break; fi
      status="instrumented-tests-failed"
      if grep -qE "status code 429|Could not resolve|Could not GET" /tmp/at.log && [ "$dep_tries" -lt 3 ]; then
        dep_tries=$((dep_tries + 1)); echo "dependency download was refused (retry $dep_tries), waiting before retrying"; sleep $((dep_tries * 45)); continue
      fi
      tail -40 /tmp/at.log
      # name the instrumented tests that failed, from the JUnit XML results
      find "$proj/app/build/outputs" -name 'TEST-*.xml' -path '*androidTest*' 2>/dev/null | while read -r xml; do
        python3 -I - "$xml" <<'PY'
import sys, xml.etree.ElementTree as ET
try:
    root = ET.parse(sys.argv[1]).getroot()
except Exception:
    sys.exit(0)
for tc in root.iter("testcase"):
    bad = tc.find("failure") if tc.find("failure") is not None else tc.find("error")
    if bad is not None:
        print(f"  FAILED: {tc.get('classname')}.{tc.get('name')}")
        msg = (bad.get("message") or bad.text or "").strip().splitlines()
        if msg:
            print("    " + msg[0][:200])
PY
      done
      if [ "$flaky_retry" -eq 0 ]; then
        flaky_retry=1; echo "instrumented tests failed — retrying once (UI tests can be flaky on a loaded emulator)"; sleep 8; continue
      fi
      break
    done
  fi
  [ "$status" = ok ] || fail=1
  results+=("$name: $status")
  echo "::endgroup::"
  adb uninstall "$pkg" >/dev/null 2>&1 || true
done
echo "==== Device test results ===="
printf '%s\n' "${results[@]}"
exit $fail
