#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -a "$ROOT/crates" "$d/"
cd "$d"
python3 - <<'PY'
from pathlib import Path
p=Path('crates/velc-string/src/wide.rs');s=p.read_text();q='ensures returned_order(a,b,usize::MAX,r)\n{unsafe{wcscmp(a,b)}}';assert s.count(q)==2;p.write_text(s.replace(q,q.replace('wcscmp(a,b)','wcscmp(b,a)'),1))
PY
if verus --crate-type lib --edition 2021 --crate-name velc --verify-module strings::wide crates/velc-ffi/src/lib.rs --compile -Cpanic=abort --emit=obj -o "$d/guard.o" >"$d/out" 2>&1;then echo 'unexpected reversed collation proof' >&2;exit 1;fi
grep -Fq 'postcondition not satisfied' "$d/out";test ! -e "$d/guard.o";echo 'PASS reversed public wcscoll rejected by its earliest-difference return contract'
