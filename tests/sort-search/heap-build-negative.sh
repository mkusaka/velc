#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
python3 - "$d" <<'PY'
from pathlib import Path
import sys
d=Path(sys.argv[1]); s=Path('crates/velc-sort/src/lib.rs').read_text()
a='        let (cmp,_charge)=unsafe {traced_compare(s,root,largest,Tracked(m.borrow()),Ghost(calls))};\n'
assert s.count(a)==1
s=s.replace(a,'''        let (_repeat,extra)=unsafe {traced_compare(s,root,largest,Tracked(m.borrow()),Ghost(calls))};
        proof { calls=extra@; }
'''+a)
(d/'sort.rs').write_text(s)
(d/'entry.rs').write_text('#![no_std]\n#[path="%s/crates/velc-caller/src/lib.rs"] mod caller;\n#[path="sort.rs"] mod sort;\n' % Path.cwd())
PY
if verus --compile --output-json --crate-name sortbench --crate-type lib --edition 2021 --emit obj -Cpanic=abort -Copt-level=3 "$d/entry.rs" -o "$d/bad.o" >"$d/results" 2>"$d/err";then
 echo 'an extra real parent callback unexpectedly satisfied the heap builder budget' >&2;exit 1
fi
test ! -e "$d/bad.o"
grep -Fq 'assertion failed' "$d/err"
grep -Fq 'assert(calls<=2*(depth as int))' "$d/err"
python3 - "$d/results" <<'PY'
import sys,json
r=json.load(open(sys.argv[1]))['verification-results']
assert r['errors']>0 and not r['encountered-vir-error']
PY
echo 'PASS heap builder linear callback budget rejects a repeated parent callback before object emission'
