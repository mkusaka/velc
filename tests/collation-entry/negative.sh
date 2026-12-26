#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -a "$ROOT/crates" "$d/"
cd "$d"
python3 - <<'PY'
from pathlib import Path
p=Path('crates/velc-string/src/wide.rs');s=p.read_text();q='{unsafe{ordered(p,q,Tracked(ma),Ghost(a),Tracked(mb),Ghost(b))}}';assert s.count(q)==1;p.write_text(s.replace(q,'{unsafe{ordered(q,p,Tracked(mb),Ghost(b),Tracked(ma),Ghost(a))}}'))
PY
if verus --crate-type lib --edition 2021 --crate-name velc --verify-module strings::wide crates/velc-ffi/src/lib.rs --compile -Cpanic=abort --emit=obj -o "$d/guard.o" >"$d/out" 2>&1;then echo 'unexpected reversed collation proof' >&2;exit 1;fi
grep -Fq 'postcondition not satisfied' "$d/out";test ! -e "$d/guard.o";echo 'PASS reversed wcscoll rejected by its earliest-difference return contract'
