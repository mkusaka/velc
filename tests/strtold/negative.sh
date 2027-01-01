#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(realpath "${VELC_ROOT:-$here/../..}")
if [[ -n ${VELC_ENV:-} ]]; then source "$VELC_ENV"; else source "$root/tools/env.sh"; fi
src=${VELC_FP_SOURCE:-$root/crates/velc-strtod/src}
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
cp "$src/"*.{rs,S} "$out/"
python3 - "$out/binary80.rs" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]); s=p.read_text()
old='else if q==u64::MAX {(J,true)}'
assert s.count(old)==1
p.write_text(s.replace(old,'else if q==u64::MAX {(0,true)}'))
PY
if verus --no-cheating --compile --crate-name velc_strtod --crate-type lib --edition 2024 -Cpanic=abort --emit=obj "$out/standalone.rs" -o "$out/carry.o" >"$out/carry.log" 2>&1; then
    echo 'wrong binary80 carry implementation was admitted' >&2; exit 1
fi
test ! -e "$out/carry.o"
grep -Fq 'postcondition not satisfied' "$out/carry.log"
printf 'rejected binary80 carry mutation\n'
