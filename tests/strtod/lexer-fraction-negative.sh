#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cp -L crates/velc-strtod/src/* "$d/"
python3 - "$d/lib.rs" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text()
old='if after_radix { fraction.wrapping_add(1) } else { fraction }'
assert s.count(old)==1
p.write_text(s.replace(old,'if !after_radix { fraction.wrapping_add(1) } else { fraction }'))
PY
if verus --output-json --crate-type=lib --edition=2024 --verify-only-module float_parse \
    --compile --emit=obj -o "$d/fraction.o" --verify-function lexer_fraction_digit "$d/standalone.rs" >"$d/proof.json" 2>&1; then
    echo 'fraction counter advanced on the wrong side of the radix' >&2
    exit 1
fi
grep -q 'postcondition not satisfied' "$d/proof.json"
test ! -e "$d/fraction.o"
echo 'PASS misplaced lexical fraction increment rejected before object'
