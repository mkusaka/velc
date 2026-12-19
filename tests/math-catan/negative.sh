#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
source verification/stage_sources.sh
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
for kind in component lane;do
    src=$(stage_verifier_sources "$d/$kind" cexp)
    python3 - "$src/catan.rs" "$kind" <<'PY'
from pathlib import Path
import sys
f=Path(sys.argv[1])
changes={'component':[('(a,x)','(a,y)')],
         # Keep the bit-vector proof's premise tied to the actual mutated calculation.
         # Its required result and the ABI postcondition are deliberately unchanged.
         'lane':[('let r=yb|(a<<32);','let r=yb|(a<<31);'),
                 ('requires r==yb|(a<<32),','requires r==yb|(a<<31),')]}[sys.argv[2]]
s=f.read_text()
for old,new in changes:
    assert s.count(old)==1
    s=s.replace(old,new)
f.write_text(s)
PY
    if verus --compile --crate-name velc_cexp --crate-type lib --edition 2024 -Cpanic=abort --emit=obj "$src/standalone.rs" -o "$d/$kind.o" >"$d/$kind.log" 2>&1;then
        echo "Incorrect catanh $kind accepted" >&2;exit 1
    fi
    test ! -e "$d/$kind.o"
    if [[ $kind = component ]];then
        grep -Fq 'postcondition not satisfied' "$d/$kind.log"
    else
        grep -Eq 'assertion failed|assertion not satisfied' "$d/$kind.log"
    fi
    grep -Fq 'catan.rs:' "$d/$kind.log"
done
echo 'PASS actual catanh component and packed lane mutations rejected before object'
