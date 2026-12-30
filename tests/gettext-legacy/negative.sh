#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
for u in mo textdomain; do
    src="crates/velc-$u/src/standalone.rs"
    if [[ $u == mo ]]; then src=crates/velc-text/src/mo.rs; fi
    python3 - "$src" "$d/$u.rs" "$u" <<'PY'
from pathlib import Path
import sys
src,d=map(Path,sys.argv[1:3]);s=src.read_text()
old,new={
'mo':('        (mid,hi)\n    } else {(mid+1,hi)}','        (mid+1,hi)\n    } else {(mid+1,hi)}'),
'textdomain':('{match published {Some(p)=>p,None=>fallback}}','{match published {Some(_p)=>fallback,None=>fallback}}'),
}[sys.argv[3]]
assert s.count(old)==1
d.write_text(s.replace(old,new))
PY
    if verus --compile --edition 2024 --crate-type lib --crate-name "velc_$u" --emit obj -o "$d/bad.o" "$d/$u.rs" >"$d/$u.log" 2>&1; then exit 1; fi
    test ! -e "$d/bad.o"
    grep -Fq 'postcondition not satisfied' "$d/$u.log"
    echo "PASS real $u route mutant rejected before object"
done
