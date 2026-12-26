#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
t=$(mktemp -d);trap 'rm -rf -- "$t"' EXIT
for pair in overlap callback returned;do
 mkdir "$t/$pair"
 python3 - "$t/$pair" "$pair" <<'PY'
from pathlib import Path
import sys
d=Path(sys.argv[1]);s=Path('crates/velc-sort/src/lib.rs').read_text()
a,b={
 'overlap':('let y=record_at(s.base,b,s.n,s.size);','let y=record_at(s.base,a,s.n,s.size);'),
 'callback':('let element=record_at(s.base,i,s.n,s.size);','let element=record_at(s.base,0,s.n,s.size);'),
 'returned':('Some(i)=>record_at(s.base,i,s.n,s.size),','Some(_i)=>record_at(s.base,0,s.n,s.size),'),
}[sys.argv[2]]
assert s.count(a)==1
(d/'sort.rs').write_text(s.replace(a,b))
(d/'entry.rs').write_text('#![no_std]\n#[path="%s/crates/velc-caller/src/lib.rs"] mod caller;\n#[path="sort.rs"] mod sort;\n' % Path.cwd())
PY
 d="$t/$pair"
 if verus --compile --output-json --crate-name sortaddress --crate-type lib --edition 2021 --emit obj -Cpanic=abort -Copt-level=3 "$d/entry.rs" -o "$d/wrong.o" >"$d/json" 2>"$d/err";then
    echo "bad $pair pointer unexpectedly verified" >&2;exit 1
 fi
 test ! -e "$d/wrong.o"
 if [[ $pair == callback ]];then
    grep -Eq 'precondition not satisfied|requires not satisfied' "$d/err"
 else
    grep -Fq 'postcondition not satisfied' "$d/err"
 fi
 grep -Fq 'sort.rs:' "$d/err"
 python3 - "$d/json" <<'PY'
import json,sys
r=json.load(open(sys.argv[1]))['verification-results']
assert r['errors']>0 and not r['encountered-vir-error']
PY
 echo "PASS real sort $pair address mutation rejected before object emission"
done
