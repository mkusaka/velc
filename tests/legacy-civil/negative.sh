#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
p=crates/velc-civil/src/standalone.rs
for case in month cutoff; do
    python3 - "$p" "$d/$case.rs" "$case" <<'PY'
from pathlib import Path
import sys
a,b=map(Path,sys.argv[1:3]);s=a.read_text()
old,new={'month':('2=>59,3=>90','2=>60,3=>90'),'cutoff':('!(-9_000_000_000..=9_000_000_000).contains(&t)','!(-9_000_000_000..=8_000_000_000).contains(&t)')}[sys.argv[3]]
assert s.count(old)==1
b.write_text(s.replace(old,new))
PY
    if verus --compile --crate-name velc_civil --crate-type lib --edition 2024 -Cpanic=abort --emit obj -o "$d/$case.o" "$d/$case.rs" >"$d/$case.log" 2>&1; then exit 1; fi
    test ! -e "$d/$case.o"
    if [[ $case == cutoff ]]; then grep -Fq 'assertion failed' "$d/$case.log"; else grep -Fq 'postcondition not satisfied' "$d/$case.log"; fi
    echo "PASS real legacy civil $case mutation rejected before object"
done
