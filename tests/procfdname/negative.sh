#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
for kind in width byte;do
    mkdir "$d/$kind"; cp -a crates/velc-procfd/src/. "$d/$kind/"
    sed -i "s|\.\./\.\./velc-|$ROOT/crates/velc-|" "$d/$kind/standalone.rs"
    python3 - "$d/$kind/standalone.rs" "$kind" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text()
old,new={
    'width':('if v>=1_000_000_000 {10}', 'if v>1_000_000_000 {10}'),
    'byte':('    48+(q%10) as u8', '    49+(q%10) as u8'),
}[sys.argv[2]]
assert s.count(old)==1;p.write_text(s.replace(old,new))
PY
    if verus --compile --crate-name velc_procfd --crate-type lib --edition 2024 -Cpanic=abort --emit obj -o "$d/bad.o" "$d/$kind/standalone.rs" >"$d/$kind.log" 2>&1;then exit 1;fi
    test ! -e "$d/bad.o"
    grep -Fq 'postcondition not satisfied' "$d/$kind.log"
    echo "PASS procfdname $kind mutation rejected before object"
done
