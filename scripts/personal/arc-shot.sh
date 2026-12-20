#!/usr/bin/env bash
set -euo pipefail

repo="$(cd "$(dirname "$0")/../.." && pwd)"
cd "$repo"
label="${1:-now}"
scene="${2:-arc-peek}"
tool="$repo/target/symbol-mask"
out="$repo/.context/shots"
mkdir -p "$out" "$repo/target"
if [[ ! -x "$tool" || scripts/personal/symbol-mask.swift -nt "$tool" ]]; then
  swiftc -O scripts/personal/symbol-mask.swift -o "$tool"
fi
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$repo/target/arc-test}"
ARDIA_SHOT_SYMBOL_TOOL="$tool" ARDIA_SHOTS="$out" ARDIA_SHOT_LABEL="$label" ARDIA_SHOT_ONLY="$scene" \
  nice cargo test -j 6 -p ardia-ui --test shots
ls "$out"/*-"$label"-[0-9][0-9].png
