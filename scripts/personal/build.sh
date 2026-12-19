#!/usr/bin/env bash
set -euo pipefail

repo="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$repo"
floor="${LUCIUS_BATTERY_FLOOR:-30}"
log="$repo/target/personal-build.log"
mkdir -p "$repo/target"

stop_tree() {
  local child
  for child in $(pgrep -P "$1"); do stop_tree "$child"; done
  kill "$1" 2>/dev/null || true
}

guard_battery() {
  local power level checks
  for ((checks = 0; checks < 720; checks++)); do
    kill -0 "$1" 2>/dev/null || return 0
    power="$(pmset -g batt)"
    level="$(grep -o '[0-9]*%' <<<"$power" | head -1 | tr -d '%')"
    if grep -q "Battery Power" <<<"$power" && [[ "${level:-100}" -le "$floor" ]]; then
      echo "Stopped the build: the battery is at $level%. Plug in and run this again." >&2
      stop_tree "$1"
      return
    fi
    sleep 20
  done
}

nice -n 10 scripts/build-gpui-macos.sh --release --brand release --out target/personal.noindex >"$log" 2>&1 &
build=$!
guard_battery "$build" &
guard=$!
trap 'kill "$guard" 2>/dev/null || true' EXIT

code=0
wait "$build" || code=$?
if [[ "$code" != 0 ]]; then
  tail -30 "$log" >&2
  echo "The build failed. The full log is $log" >&2
  exit "$code"
fi
scripts/personal/personalize-build.sh
echo "Built. Run scripts/personal/install.sh. It waits for Lucius to close if it is open."
