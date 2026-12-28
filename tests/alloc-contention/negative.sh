#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
for k in tag lane warm;do
 mkdir "$d/$k";cp -a crates/velc-{alloc,contract} "$d/$k";s=$d/$k/velc-alloc/src
 python3 - "$s/pool_logic.rs" "$k" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);a,b={'tag':(' {128+bank} else {bank}', ' {bank} else {bank}'),'lane':('{(tid%4) as usize}', '{(tid%3) as usize}'),'warm':('(!active || bank>=4)', '(!active || bank>=5)')}[sys.argv[2]];s=p.read_text();assert s.count(a)==1;p.write_text(s.replace(a,b))
PY
 if verus --compile --crate-name velc_alloc --crate-type lib --edition 2024 -Cpanic=abort --emit obj -o "$d/$k.o" "$s/lib.rs" >"$d/$k.log" 2>&1;then exit 1;fi
 test ! -e "$d/$k.o";grep -Fq 'postcondition not satisfied' "$d/$k.log"
done
echo 'PASS allocator contention mutations: wrong task lane, dropped sticky bit and excess retained slab rejected by verifier'
