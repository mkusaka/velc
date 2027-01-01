#!/usr/bin/env bash
# Corrupt the fraction on the executing default hex path without changing its
# digit contract. The verifier must not emit an object.
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
src=${VELC_FP_SOURCE:-$here/../../crates/velc-strtod/src}
if [[ -n ${VELC_ENV:-} ]]; then source "$VELC_ENV"
else source "$here/../../tools/env.sh"; fi
tmp=$(mktemp -d);trap 'rm -rf "$tmp"' EXIT
cp "$src/"*.rs "$src/"*.S "$tmp/"
opts=(--crate-name velc_strtod --edition 2024 --crate-type lib
    --verify-only-module float_parse::hex --verify-function tail_digit "$tmp/standalone.rs")
verus "${opts[@]}" >"$tmp/clean.log" 2>&1 || { cat "$tmp/clean.log" >&2; exit 1; }
python3 - "$tmp/hex.rs" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text()
old="{ x*16+d as u64 }"
assert s.count(old)==1
p.write_text(s.replace(old,"{ x*16+(d/2) as u64 }"))
PY
if verus "${opts[@]}" --compile --emit=obj -o "$tmp/mutant.o" >"$tmp/log" 2>&1; then
    echo "mutation of hexadecimal digit accumulation incorrectly verified" >&2; exit 1
fi
test ! -e "$tmp/mutant.o"
grep -q 'postcondition not satisfied' "$tmp/log" && grep -Fq 'x*16+(d/2) as u64' "$tmp/log" || { cat "$tmp/log"; exit 1; }
echo 'PASS mutation of hexadecimal digit accumulation rejected; no emitted object'
