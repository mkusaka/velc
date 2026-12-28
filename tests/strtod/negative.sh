#!/usr/bin/env bash
# Real verifier negative: leave the tail of a hexadecimal long double out of the
# one rounding while the contract stays. No output should be emitted.
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
src=${VELC_FP_SOURCE:-$here/../../crates/velc-strtod/src}
if [[ -n ${VELC_ENV:-} ]]; then source "$VELC_ENV"
else source "$here/../../tools/env.sh"; fi
tmp=$(mktemp -d);trap 'rm -rf "$tmp"' EXIT
cp "$src/"*.rs "$src/"*.S "$tmp/"
python3 - "$tmp/binary80.rs" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text()
old="{(2*first+1,0,bias,up)}"
assert s.count(old)==1
p.write_text(s.replace(old,"{(2*first,0,bias,up)}"))
PY
if verus --compile --edition 2024 --crate-type lib \
    -Copt-level=3 -Cpanic=abort --emit=obj "$tmp/standalone.rs" -o "$tmp/mutant.o" >"$tmp/log" 2>&1; then
    echo "mutation of the hexadecimal rounding incorrectly verified" >&2; exit 1
fi
test ! -e "$tmp/mutant.o"
grep -q 'postcondition not satisfied' "$tmp/log" || { cat "$tmp/log"; exit 1; }
echo 'PASS mutation of the hexadecimal rounding rejected; no emitted object'
