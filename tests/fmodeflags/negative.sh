#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
s=$(mktemp -d)
trap 'rm -rf -- "$s"' EXIT
source "$ROOT/verification/stage_sources.sh"
src=$(stage_verifier_sources "$s/closure" stdio)
python3 - "$src/output_bounds.rs" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]); s=p.read_text()
a="let bit=match c{b'+'=>MODE_PLUS,b'e'=>MODE_CLOEXEC,b'x'=>MODE_EXCLUSIVE,_=>0};"
assert s.count(a)==1
p.write_text(s.replace(a,a.replace('MODE_EXCLUSIVE','0')))
PY
if verus --compile --emit obj -o "$s/mutant.o" --crate-name velc_stdio --crate-type lib --edition 2024 "$src/standalone.rs" >"$s/log" 2>&1; then
    echo 'Unexpected proof acceptance of omitted exclusive bit'; exit 1
fi
test ! -e "$s/mutant.o"
grep -F 'assertion failed' "$s/log" >/dev/null
grep -F 'opt_byte(data[i as int]).unwrap_or(0)==bit' "$s/log" >/dev/null
echo 'PASS __fmodeflags executable exclusive-bit mutation rejected before object emission'
