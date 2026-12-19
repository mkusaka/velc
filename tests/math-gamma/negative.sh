#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
source verification/stage_sources.sh
src=$(stage_verifier_sources "$d/unit" gamma)
for mutant in dispatch factorial_slot; do
 cp crates/velc-gamma/src/standalone.rs "$src/"
 python3 - "$src/standalone.rs" "$mutant" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text()
a,b={'dispatch':('ix<0x3c90_0000 {GammaPath::Reciprocal}', 'ix<0x3c80_0000 {GammaPath::Reciprocal}'),
     'factorial_slot':('match n {1..=23=>Some((n-1) as usize)', 'match n {1..=22=>Some((n-1) as usize)')}[sys.argv[2]]
assert s.count(a)==1
p.write_text(s.replace(a,b))
PY
 if verus --no-cheating --output-json --crate-type lib --edition 2024        --compile --emit obj -o "$d/$mutant.o" "$src/standalone.rs" >"$d/$mutant.log" 2>&1;then
    echo "mutation passed unexpectedly ($mutant)" >&2; exit 1
 fi
 grep -q 'postcondition not satisfied' "$d/$mutant.log"
 test ! -e "$d/$mutant.o"
done
echo 'PASS gamma native threshold and factorial-bound mutations rejected before object'
