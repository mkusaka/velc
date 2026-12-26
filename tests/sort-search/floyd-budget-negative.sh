#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
python3 - "$d" <<'PY'
from pathlib import Path
import sys
d=Path(sys.argv[1]);s=Path('crates/velc-sort/src/lib.rs').read_text()
a='        if l+1<end && unsafe {compare(s,l,l+1,Tracked(m.borrow()))}<0 {child=l+1;}\n'
assert s.count(a)==1
s=s.replace(a,'''        if l+1<end {
            let _repeat=unsafe {compare(s,l,l+1,Tracked(m.borrow()))};
            proof { down=down+1; }
        }
'''+a)
(d/'sort.rs').write_text(s)
(d/'entry.rs').write_text('#![no_std]\n#[path="%s/crates/velc-caller/src/lib.rs"] mod caller;\n#[path="sort.rs"] mod sort;\n' % Path.cwd())
PY
if verus --compile --output-json --crate-name sortbench --crate-type lib --edition 2021 --emit obj -Cpanic=abort -Copt-level=3 "$d/entry.rs" -o "$d/bad.o" >"$d/results" 2>"$d/err";then
 echo 'repeated sibling callback unexpectedly satisfied the Floyd budget' >&2;exit 1
fi
test ! -e "$d/bad.o"
grep -Fq 'invariant not satisfied at end of loop body' "$d/err"
grep -Fq 'heap_band(node as int,depth), 0<=down<=depth' "$d/err"
python3 - "$d/results" <<'PY'
import sys,json
r=json.load(open(sys.argv[1]))['verification-results']
assert r['errors']>0 and not r['encountered-vir-error']
PY
echo 'PASS Floyd extraction callback budget rejects a repeated sibling callback before object emission'
