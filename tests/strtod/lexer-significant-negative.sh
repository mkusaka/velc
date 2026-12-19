#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cp -L crates/velc-strtod/src/* "$d/"
for mode in keep drop; do
    cp crates/velc-strtod/src/lib.rs "$d/"
    python3 - "$d/lib.rs" "$mode" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text()
old,new={
    'keep': ('{ kept+1 }','{ kept }'),
    'drop': ('(removed.wrapping_add(1),sticky | (digit!=0))',
             '(removed.wrapping_add(2),sticky | (digit!=0))')
}[sys.argv[2]]
assert s.count(old)==1
p.write_text(s.replace(old,new))
PY
    if verus --output-json --crate-type=lib --edition=2024 --verify-only-module float_parse \
        --compile --emit=obj -o "$d/$mode.o" --verify-function "lexer_${mode}_digit" "$d/standalone.rs" >"$d/$mode.json" 2>&1; then
        echo "incorrect lexical $mode counter unexpectedly verified" >&2
        exit 1
    fi
    grep -q 'postcondition not satisfied' "$d/$mode.json"
    test ! -e "$d/$mode.o"
done
echo 'PASS omitted retained and doubled discarded digit increments rejected before object'
