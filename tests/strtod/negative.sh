#!/usr/bin/env bash
# Flip a retained bit of the hexadecimal window used by the shipped ring.
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
src=${VELC_FP_SOURCE:-$here/../../crates/velc-strtod/src}
if [[ -n ${VELC_ENV:-} ]]; then source "$VELC_ENV"
else source "$here/../../tools/env.sh"; fi
tmp=$(mktemp -d);trap 'rm -rf "$tmp"' EXIT
cp "$src/"*.rs "$src/"*.S "$tmp/"
opts=(--crate-name velc_strtod --edition 2024 --crate-type lib
    --verify-only-module float_parse --verify-function hex_window "$tmp/standalone.rs")
verus "${opts[@]}" >"$tmp/clean.log" 2>&1 || { cat "$tmp/clean.log" >&2; exit 1; }
python3 - "$tmp/lib.rs" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text()
old="(head,width,cut)"
assert s.count(old)==1
p.write_text(s.replace(old,"(head^1,width,cut)"))
PY
if verus "${opts[@]}" --compile --emit=obj -o "$tmp/mutant.o" >"$tmp/log" 2>&1; then
    echo 'wrong hexadecimal window verified' >&2; exit 1
fi
test ! -e "$tmp/mutant.o"
grep -q 'postcondition not satisfied' "$tmp/log" && grep -Fq '(head^1,width,cut)' "$tmp/log" || { cat "$tmp/log" >&2; exit 1; }
echo 'PASS live binary80 hexadecimal window rejects a flipped retained bit; no emitted object'
