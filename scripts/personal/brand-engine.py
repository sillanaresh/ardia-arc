#!/usr/bin/env python3
import re
import struct
import sys
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]
LOGOS = REPO / "assets/brand/lucius/logo"
THEME = REPO / "engine/chromium/src/chrome/app/theme"
WORD = re.compile(rb"(?<![A-Za-z0-9_])Ardia(?![A-Za-z0-9_])")
AN = re.compile(rb"(?<![A-Za-z])([Aa])n (?=Ardia(?![A-Za-z0-9_]))")
KEEP = re.compile(rb"https?://|ardia\.dev|Safe Storage")
HEADER = "<IBxxxHH"


def read(blob):
    version, encoding, count, aliases = struct.unpack_from(HEADER, blob)
    if version != 5:
        raise SystemExit(f"pak version {version} isn't supported")
    table = [struct.unpack_from("<HI", blob, 12 + 6 * i) for i in range(count + 1)]
    after = 12 + 6 * (count + 1)
    entries = [(table[i][0], blob[table[i][1] : table[i + 1][1]]) for i in range(count)]
    return encoding, entries, blob[after : after + 4 * aliases], aliases


def write(encoding, entries, alias_table, aliases):
    at = 12 + 6 * (len(entries) + 1) + len(alias_table)
    table = []
    for name, body in entries:
        table.append(struct.pack("<HI", name, at))
        at += len(body)
    table.append(struct.pack("<HI", 0, at))
    head = struct.pack(HEADER, 5, encoding, len(entries), aliases)
    return head + b"".join(table) + alias_table + b"".join(body for _, body in entries)


def worded(body):
    if KEEP.search(body):
        return body
    return WORD.sub(b"Lucius", AN.sub(rb"\1 ", body))


def logos():
    swaps = {}
    for path in THEME.rglob("product_logo_[0-9]*.png"):
        old = path.read_bytes()
        side = struct.unpack(">I", old[16:20])[0]
        new = LOGOS / f"{side}.png"
        if new.exists():
            swaps[old] = new.read_bytes()
    return swaps


def rewrite(path, change):
    blob = path.read_bytes()
    encoding, entries, alias_table, aliases = read(blob)
    if write(encoding, entries, alias_table, aliases) != blob:
        raise SystemExit(f"{path} doesn't survive a round trip, so it was left alone")
    fresh = [(name, change(body)) for name, body in entries]
    count = sum(a != b for a, b in zip(entries, fresh))
    if count:
        path.write_bytes(write(encoding, fresh, alias_table, aliases))
    return count


def main():
    resources = Path(sys.argv[1]) / "Contents/Frameworks/Chromium Framework.framework/Resources"
    texts = sum(rewrite(p, worded) for p in sorted(resources.glob("*.lproj/locale.pak")))
    swaps = logos()
    pictures = sum(rewrite(resources / n, lambda b: swaps.get(b, b)) for n in ("resources.pak", "chrome_100_percent.pak", "chrome_200_percent.pak"))
    print(f"engine: {texts} texts and {pictures} logos renamed")


if __name__ == "__main__":
    main()
