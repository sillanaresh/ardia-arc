#!/usr/bin/env python3
import json
import re
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
OLD, NEW = "Ardia", "Lucius"
WORD = re.compile(r"(?<![A-Za-z0-9_])Ardia(?![A-Za-z0-9_])")
AN = re.compile(r"(?<![A-Za-z])([Aa])n (?=Ardia(?![A-Za-z0-9_]))")
LITERAL = re.compile(r'b?r(#*)"(?:.|\n)*?"\1|b?"(?:\\.|[^"\\])*"|\'(?:\\.|[^\'\\])\'', re.S)

CRATES = ("ardia-app", "ardia-app-host", "ardia-engine", "ardia-omnibox", "ardia-state", "ardia-sync", "ardia-ui", "ardia-webkit")

KEEP = re.compile(
    r"https?://\S*Ardia|ardia\.dev|X-Ardia|dev\.ardia|registeredAppUser|0083;"
    r"|[/\\]Ardia|Ardia[-/.:]\S|Ardia\\(?!n)|Ardia copy\.app|Ardia Nightly"
    r"|Ardia (Safe Storage|Helper|Sync|Tab History|GPUI|Browser|Recovery Kit|Bookmarks|put back)"
    r"|Ardia (Connected Accounts|Plugins|Shared|Share Staging|Translate|Notifications\.lnk|secret$)"
    r"|^Ardia $|^Ardia _"
    r"|report server|liking Ardia|approve Ardia|opened today|Ardia's (catalog|signed list|official|repository|rpm)"
    r"|official Ardia|Official Ardia|update from Ardia|\.rpm|Ardia service",
)

BARE = {
    "crates/ardia-app/src/control_ops/menus.rs",
    "crates/ardia-app/src/menu_bridge.rs",
    "crates/ardia-app/src/shell.rs",
    "crates/ardia-app/src/shell/utility.rs",
    "crates/ardia-app/src/menu_bridge/macos/mod.rs",
    "crates/ardia-app/src/menu_bridge/tests/macos.rs",
    "crates/ardia-app/src/shell/menu.rs",
    "crates/ardia-app/src/undo_reopen/macos.rs",
    "crates/ardia-app/tests/hosted_input.rs",
    "crates/ardia-engine/src/macos/menu.rs",
    "crates/ardia-engine/tests/appkit_main_thread.rs",
    "crates/ardia-webkit/src/downloads/macos/destination.rs",
}
BARE_EXCEPT = {"crates/ardia-ui/src/omnibox/labels.rs"}

SKIP = {
    "crates/ardia-app/src/webui_import.rs",
    "crates/ardia-app/src/linux_update_kind.rs",
    "crates/ardia-app/src/linux_updates_tests.rs",
    "crates/ardia-app/src/windows_updates.rs",
}

DATA = ("crates/ardia-ui/src/i18n/zh_hans.json", "crates/ardia-app/src/control_ops/setting_schemas.json", "crates/ardia-ui/src/settings/whats_sent.json")
PLISTS = ("crates/ardia-app/resources/Info.plist", "crates/ardia-app/resources/release/Info.plist")


def renamed(text):
    return WORD.sub(NEW, AN.sub(r"\1 ", text))


def literal(text, bare):
    inner = text.strip("br#").strip('"')
    if not WORD.search(inner) or KEEP.search(inner) or (inner == OLD and not bare):
        return text
    return renamed(text)


def rust(path):
    name = path.relative_to(REPO).as_posix()
    bare = name in BARE or (name.startswith("crates/ardia-ui/") and name not in BARE_EXCEPT)
    return LITERAL.sub(lambda m: literal(m.group(), bare), path.read_text())


def strings(value):
    if isinstance(value, str):
        return value if KEEP.search(value) else renamed(value)
    if isinstance(value, list):
        return [strings(v) for v in value]
    if isinstance(value, dict):
        return {strings(k): strings(v) for k, v in value.items()}
    return value


def data(path):
    text = path.read_text()
    return re.sub(r'"(?:\\.|[^"\\])*"', lambda m: literal(m.group(), True), text)


def plist(path):
    return re.sub(r"(?<=<string>)[^<]* [^<]*(?=</string>)", lambda m: renamed(m.group()), path.read_text())


def main():
    jobs = [(p, rust) for c in CRATES for p in sorted((REPO / "crates" / c).rglob("*.rs"))]
    jobs += [(REPO / p, data) for p in DATA] + [(REPO / p, plist) for p in PLISTS]
    changed = []
    for path, change in jobs:
        name = path.relative_to(REPO).as_posix()
        if name in SKIP:
            continue
        before, after = path.read_text(), change(path)
        if path.suffix == ".json":
            json.loads(after)
        if before != after:
            changed.append(name)
            if "--check" not in sys.argv:
                path.write_text(after)
    print(f"{len(changed)} files renamed")


if __name__ == "__main__":
    main()
