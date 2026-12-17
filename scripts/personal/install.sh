#!/usr/bin/env bash
set -euo pipefail

repo="$(cd "$(dirname "$0")/../.." && pwd)"
built="$repo/target/personal.noindex/Ardia.app"
installed="/Applications/Ardia.app"
config="$HOME/.config/ardia"

[[ -d "$built" ]] || { echo "No personal build at $built. Build it first."; exit 1; }
if pgrep -f "$installed/Contents/MacOS/" >/dev/null; then
  echo "Ardia is still open. Quit it with Cmd+Q, then run this again."
  exit 1
fi

stamp="$(date +%Y%m%d-%H%M%S)"
backup="$HOME/ardia-backup.noindex/$stamp"
mkdir -p "$backup"
if [[ -d "$installed" ]]; then
  mv "$installed" "$backup/Ardia.app"
fi
if [[ -d "$config" ]]; then
  cp -R "$config" "$backup/config"
fi
ditto "$built" "$installed"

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
    "layout": {"show": ["spaceName", "arcFolders", "arcCommandBar", "arcFieldButtons", "arcRows", "arcToolbar", "arcToast"]},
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

echo "Installed the Arc-style Ardia."
echo "The official app and your old config are saved in $backup"
echo "Open Ardia. If macOS asks about \"Ardia Safe Storage\", choose Always Allow."
echo "To go back: quit Ardia, then run: rm -rf \"$installed\" && mv \"$backup/Ardia.app\" \"$installed\""
