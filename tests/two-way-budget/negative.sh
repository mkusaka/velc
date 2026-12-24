#!/usr/bin/env bash
# One extra real symbol-pair observation per critical iteration. Verifier only.
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"; source verification/stage_sources.sh
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
src=$(stage_verifier_sources "$d/input" ffi)
python3 - "$d/input/crates/velc-string/src/verified_find.rs" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text()
a='''        let ghost prev=(k as int)+(j as int)+(r as int);
        let a=unsafe { symbol(s,k+r,fold,rev,Ghost(raw)) };'''
b='''        let ghost prev=(k as int)+(j as int)+(r as int);
        let _extra_a=unsafe { symbol(s,k+r,fold,rev,Ghost(raw)) };
        let _extra_b=unsafe { symbol(s,j+r,fold,rev,Ghost(raw)) };
        proof { pairs = pairs+1; }
        let a=unsafe { symbol(s,k+r,fold,rev,Ghost(raw)) };'''
assert s.count(a)==1; p.write_text(s.replace(a,b))
PY
if verus --compile --output-json --verify-module strings::verified_find --crate-name velc --crate-type lib --edition 2021 -Cpanic=abort --emit obj -o "$d/wrong.o" "$src/lib.rs" >"$d/result.json" 2>"$d/diagnostic"; then
    echo "two pairs charged to one step unexpectedly proved" >&2; exit 1
fi
test ! -e "$d/wrong.o"
grep -Fq 'verified_find.rs:' "$d/diagnostic"
grep -Fq 'invariant not satisfied at end of loop body' "$d/diagnostic"
python3 - "$d/result.json" <<'PY'
import json,sys
r=json.load(open(sys.argv[1]))['verification-results']
assert r.get('success') is not True and r['errors'] > 0 and not r['encountered-vir-error']
PY
echo 'PASS Two-Way comparison budget rejects a double charged critical iteration before object emission'
