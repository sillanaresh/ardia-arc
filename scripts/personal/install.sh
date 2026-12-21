#!/usr/bin/env bash
set -euo pipefail

self="$(cd "$(dirname "$0")" && pwd)/$(basename "$0")"
repo="$(cd "$(dirname "$0")/../.." && pwd)"
built="$repo/target/personal.noindex/Ardia.app"
log="$repo/target/personal-install.log"
apps="${LUCIUS_APPLICATIONS:-/Applications}"
installed="$apps/Lucius.app"
former="$apps/Ardia.app"
lsregister=/System/Library/Frameworks/CoreServices.framework/Frameworks/LaunchServices.framework/Support/lsregister
config="$HOME/.config/ardia"
plugin="$repo/extras/plugins/alfred"
store="$HOME/ardia-backup.noindex"
staged="$store/next/Lucius.app"
waiting="$store/waiting.pid"
open_app="^($installed|$former)/Contents/MacOS/"

stop_earlier_wait() {
  local pid
  [[ -f "$waiting" ]] || return 0
  pid="$(cat "$waiting")"
  if ps -p "$pid" -o command= 2>/dev/null | grep -q "personal/install.sh"; then
    kill "$pid" 2>/dev/null || true
  fi
  rm -f "$waiting"
}

stage() {
  rm -rf "$store/next"
  mkdir -p "$store/next"
  ditto "$built" "$staged"
  codesign --verify --strict "$staged"
}

wait_until_closed() {
  python3 -I - "$open_app" <<'PY'
import select, subprocess, sys

def open_pids():
    found = subprocess.run(["pgrep", "-f", sys.argv[1]], capture_output=True, text=True)
    return [int(pid) for pid in found.stdout.split()]

while pids := open_pids():
    queue = select.kqueue()
    watched = 0
    for pid in pids:
        closing = select.kevent(
            pid,
            select.KQ_FILTER_PROC,
            select.KQ_EV_ADD | select.KQ_EV_ONESHOT,
            select.KQ_NOTE_EXIT,
        )
        try:
            queue.control([closing], 0)
            watched += 1
        except ProcessLookupError:
            pass
    if watched:
        queue.control(None, 1)
    queue.close()
PY
}

write_settings() {
  mkdir -p "$config/themes"
  python3 -I - "$config" <<'PY'
import json, os, sys
config = sys.argv[1]
theme = {
    "$schema": "../theme.schema.json",
    "light": {
        "textTab": "#0C0A3C",
        "tabSelectedText": "#0C0A3C",
        "tabSelected": "#F3F3F5",
        "tabHover": "rgba(0,0,0,0.05)",
        "pinnedRestingStroke": "rgba(0,0,0,0)",
        "tabSelectedBorder": ["rgba(255,255,255,0)", "rgba(0,0,0,0)"],
        "tabSelectedShadow": "rgba(0,0,0,0.22)",
        "tabSelectedShadowRadius": 1,
        "icon": "rgba(0,0,0,0.64)",
        "iconDisabled": "rgba(0,0,0,0.27)",
    },
    "metrics": {"rowHeight": 36, "rowGap": 5, "sidebarWidth": 228},
    "layout": {"show": ["spaceName", "arcFolders", "arcCommandBar", "arcFieldButtons", "arcRows", "arcToolbar", "arcToast", "utilityBelt", "dragCapture", "plainPanels", "arcSplit", "arcMenus"]},
}
with open(os.path.join(config, "themes", "arc.json"), "w") as f:
    json.dump(theme, f, indent=2)
    f.write("\n")
path = os.path.join(config, "config.json")
try:
    with open(path) as f:
        current = json.load(f)
except FileNotFoundError:
    current = {"$schema": "./config.schema.json"}
current["theme"] = "arc"
settings = current.setdefault("settings", {})
settings.update({
    "showTabMenuButton": False,
    "newTabButtonPosition": "top",
    "showTabHoverMenu": False,
    "commandBarStart": {"openTabs": {"limit": 5}},
})
with open(path, "w") as f:
    json.dump(current, f, indent=2)
    f.write("\n")
PY
}

write_plugin() {
  local target="$config/plugins/$(basename "$plugin")"
  mkdir -p "$target"
  rsync -a --delete --exclude test "$plugin/" "$target/"
}

swap_in() {
  local stamp backup app had=""
  trap '' TERM HUP
  stamp="$(date +%Y%m%d-%H%M%S)"
  backup="$store/$stamp"
  mkdir -p "$backup"
  if [[ -d "$config" ]]; then
    cp -R "$config" "$backup/config"
  fi
  for app in "$installed" "$former"; do
    [[ -d "$app" ]] || continue
    had="$(basename "$app")"
    mv "$app" "$backup/$had"
  done
  if ! mv "$staged" "$installed"; then
    [[ -z "$had" ]] || mv "$backup/$had" "$apps/$had"
    echo "Could not put the new Lucius in place. The app you had is back."
    exit 1
  fi
  write_settings
  write_plugin
  rm -f "$waiting"
  rm -rf "$store/next"
  [[ -z "$had" ]] || "$lsregister" -u "$backup/$had" 2>/dev/null || true
  "$lsregister" -f "$installed" 2>/dev/null || true

  echo "Installed Lucius at $(date +%H:%M:%S)."
  echo "The app you had and your old config are saved in $backup"
  if [[ -n "$had" ]]; then
    echo "To go back: quit Lucius, then run: rm -rf \"$installed\" && mv \"$backup/$had\" \"$apps/$had\""
  fi
}

main() {
  if [[ "${1:-}" == "--wait" ]]; then
    wait_until_closed
    swap_in
    return
  fi
  [[ -d "$built" ]] || { echo "No personal build at $built. Build it first."; exit 1; }
  stop_earlier_wait
  stage
  if pgrep -f "$open_app" >/dev/null; then
    nohup "$self" --wait >"$log" 2>&1 </dev/null &
    echo "$!" >"$waiting"
    echo "Lucius is open. The new version goes in by itself when Lucius is closed."
    echo "The result is written to $log"
    return
  fi
  swap_in
}

main "$@"
exit
