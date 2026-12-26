#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
python3 - "$d" <<'PY'
from pathlib import Path
import sys
d=Path(sys.argv[1]); s=Path('crates/velc-sort/src/lib.rs').read_text()
a='                let (c,_charged)=unsafe {traced_compare(s,j-1,j,Tracked(m.borrow()),Ghost(count))};\n'
assert s.count(a)==1
s=s.replace(a,'''                if j==1 {
                    let (_extra,_charge)=unsafe {traced_compare(s,j-1,j,Tracked(m.borrow()),Ghost(count))};
                    proof { count=_charge@; }
                }
'''+a)
(d/'sort.rs').write_text(s)
(d/'entry.rs').write_text('#![no_std]\n#[path="%s/crates/velc-caller/src/lib.rs"] mod caller;\n#[path="sort.rs"] mod sort;\n' % Path.cwd())
PY
if verus --compile --output-json --crate-name sortbench --crate-type lib --edition 2021 --emit obj -Cpanic=abort -Copt-level=3 "$d/entry.rs" -o "$d/bad.o" >"$d/results" 2>"$d/err";then
 echo 'Repeated actual insertion callback unexpectedly satisfied its comparison ceiling' >&2; exit 1
fi
test ! -e "$d/bad.o"
grep -Fq 'assertion failed' "$d/err"
grep -Fq 'assert(count<=i)' "$d/err"
python3 - "$d/results" <<'PY'
import sys,json
r=json.load(open(sys.argv[1]))['verification-results']
assert r['errors']>0 and not r['encountered-vir-error']
PY
echo 'PASS repeated terminal insertion callback exceeds the live comparison budget'
