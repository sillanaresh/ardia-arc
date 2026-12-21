#!/usr/bin/env bash
set -euo pipefail

repo="$(cd "$(dirname "$0")/../.." && pwd)"
source_app="${LUCIUS_TRY_APP:-$repo/target/personal.noindex/Ardia.app}"
stage="$repo/target/try.noindex"
app="$stage/Lucius.app"
data="$HOME/lucius-try"
lsregister=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister

usage() {
  cat <<'HELP'
Runs a hidden copy of the built Lucius with its own empty profile.

  try.sh start [address ...]   copy, sign and open it behind everything, with the Arc look
  try.sh shot <file.png>       print its window's size and save a picture of it
  try.sh ask '<json>'          send one control request, such as {"method":"workspace"}
  try.sh stop                  quit it and delete the copy and its profile

Pages can be driven over DevTools at http://127.0.0.1:9333/json/list.
LUCIUS_TRY_APP picks another app to copy, such as /Applications/Lucius.app.
HELP
}

running() { pgrep -f "^$app/Contents/MacOS/" | head -1 || true; }

start() {
  stop
  mkdir -p "$stage/frames" "$data/config/themes"
  chmod 700 "$data"
  ditto "$source_app" "$app"
  /usr/libexec/PlistBuddy -c "Set :CFBundleIdentifier io.github.sillanaresh.lucius.try" "$app/Contents/Info.plist"
  local identity
  identity="$(security find-identity -v -p codesigning | sed -n 's/.*"\(Apple Development: [^"]*\)".*/\1/p' | head -1)"
  codesign --force --sign "${identity:--}" --entitlements "$repo/crates/ardia-app/resources/Ardia.entitlements" "$app" 2>/dev/null
  cp "$HOME/.config/ardia/themes/arc.json" "$data/config/themes/arc.json"
  python3 -I - "$HOME/.config/ardia/config.json" "$data/config/config.json" <<'PY'
import json, sys
with open(sys.argv[1]) as f:
    config = json.load(f)
config.setdefault("settings", {}).update({"addressBar": "sidebar", "newTabOpens": "commandBar", "interfaceStyle": "classic", "pageFrame": 0, "extendWebsiteColor": False, "glassTintWithTheme": False})
with open(sys.argv[2], "w") as f:
    json.dump(config, f, indent=2)
PY
  local pages=() page
  for page in "$@"; do pages+=(--open-url "$page"); done
  open -g -n --env ARDIA_BACKGROUND=1 --env ARDIA_DATA_DIR="$data" --env ARDIA_TEST_INPUT=1 \
    --env ARDIA_REMOTE_DEBUGGING_PORT=9333 --env ARDIA_FRAME_TAP="$stage/frames" \
    "$app" --args --no-onboarding ${pages[@]+"${pages[@]}"}
  local tries
  for ((tries = 0; tries < 160; tries++)); do
    if [[ -S "$data/ArdiaControl.sock" ]] && curl -s http://127.0.0.1:9333/json/version >/dev/null; then
      echo "running as $(running)"
      return
    fi
    sleep 0.25
  done
  echo "The hidden copy didn't start within 40 seconds." >&2
  exit 1
}

window() {
  swift - "$(running)" <<'SWIFT'
import CoreGraphics
import Foundation
let pid = Int(CommandLine.arguments[1])
let all = CGWindowListCopyWindowInfo([.optionAll], kCGNullWindowID) as! [[String: Any]]
let sized = all.filter { $0[kCGWindowOwnerPID as String] as? Int == pid }.map { w -> (Int, Double, Double) in
    let b = w[kCGWindowBounds as String] as! [String: Any]
    return (w[kCGWindowNumber as String] as! Int, b["Width"] as! Double, b["Height"] as! Double)
}
if let w = sized.max(by: { $0.1 * $0.2 < $1.1 * $1.2 }) { print(w.0, Int(w.1), Int(w.2)) }
SWIFT
}

shot() {
  local id width height
  read -r id width height < <(window)
  echo "window ${width}x${height}"
  if ! screencapture -x -o -l"$id" "$1" 2>/dev/null; then
    echo "No picture: macOS can't capture windows while the screen is locked or asleep." >&2
    exit 1
  fi
  echo "saved to $1"
}

ask() {
  python3 -I - "$data/ArdiaControl.sock" "$1" <<'PY'
import json, socket, sys
request = {"id": 1, **json.loads(sys.argv[2])}
link = socket.socket(socket.AF_UNIX)
link.settimeout(15)
link.connect(sys.argv[1])
link.sendall(json.dumps(request).encode() + b"\n")
answer = b""
while not answer.endswith(b"\n"):
    part = link.recv(1 << 20)
    if not part:
        break
    answer += part
print(answer.decode().strip())
PY
}

stop() {
  local pid
  pid="$(running)"
  if [[ -n "$pid" ]]; then
    kill "$pid"
    local tries
    for ((tries = 0; tries < 200; tries++)); do
      kill -0 "$pid" 2>/dev/null || break
      sleep 0.1
    done
    if kill -0 "$pid" 2>/dev/null; then
      echo "The hidden copy ($pid) is still closing, so its files were left in place." >&2
      exit 1
    fi
  fi
  if [[ -d "$app" ]]; then
    "$lsregister" -u "$app" 2>/dev/null || true
    "$lsregister" -f /Applications/Lucius.app 2>/dev/null || true
  fi
  rm -rf "$stage" "$data"
}

case "${1:-}" in
  start) shift; start "$@" ;;
  shot) shot "${2:?give a file to save}" ;;
  ask) ask "${2:?give a JSON request}" ;;
  stop) stop ;;
  *) usage ;;
esac
