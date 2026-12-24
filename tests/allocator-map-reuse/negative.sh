#!/usr/bin/env bash
set -euo pipefail;source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -a crates/velc-alloc/src "$d/src";python3 - "$d/src/pool_logic.rs" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text();a='{match n {8192=>Some(0),20480=>Some(1),69632=>Some(2),_=>None}}';assert s.count(a)==1;p.write_text(s.replace(a,a.replace('20480=>Some(1)','20480=>Some(0)')))
PY
if verus --compile --crate-name velc_alloc --no-cheating --crate-type lib --edition 2024 -Cpanic=abort --emit obj -o "$d/bad.o" "$d/src/standalone.rs" >"$d/diag" 2>&1;then exit 1;fi
test ! -e "$d/bad.o";grep -q 'postcondition not satisfied' "$d/diag"
echo 'PASS medium map size-class mutation denied before object'
for mode in offset limit;do
 cp crates/velc-alloc/src/pool_logic.rs "$d/src/pool_logic.rs"
 python3 - "$d/src/pool_logic.rs" "$mode" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text();i,j=({'offset':('data.checked_sub(base)!=Some(32)','data.checked_sub(base)!=Some(16)'), 'limit':('<=98304,','<=98303,')})[sys.argv[2]];assert s.count(i)==1;p.write_text(s.replace(i,j))
PY
 if verus --compile --crate-name velc_alloc --no-cheating --crate-type lib --edition 2024 -Cpanic=abort --emit obj -o "$d/bad.o" "$d/src/standalone.rs" >"$d/$mode" 2>&1;then exit 1;fi
 test ! -e "$d/bad.o";grep -Fq 'postcondition not satisfied' "$d/$mode"
done
echo 'PASS medium map executable publication offset and exact 96 KiB bound mutations'
