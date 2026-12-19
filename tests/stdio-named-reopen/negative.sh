#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname "$0")" && pwd)
source "$here/../../tools/env.sh"
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
cp -r "$ROOT/crates/velc-stdio/src/." "$t/"
cd "$t"
for kind in eio non_descriptor; do
    cp "$ROOT/crates/velc-stdio/src/seek_math.rs" seek_math.rs
    line=$(python3 - "$kind" <<'PY'
from pathlib import Path
import sys
p=Path("seek_math.rs")
s=p.read_text()
old='{err==29 && (!named || fd_backed)}'
new={
    'eio':'{(err==29 || err==5) && (!named || fd_backed)}',
    'non_descriptor':'{err==29 && (!named || fd_backed || named)}',
}[sys.argv[1]]
mark='ensures r==(err==29 && (!named || fd_backed))'
assert s.count(old)==1 and s.count(mark)==1 and new not in s
p.write_text(s.replace(old,new,1))
print(s.count('\n',0,s.index(mark))+1)
PY
)
    test ! -e "$kind.o"
    rc=0
    verus --multiple-errors 0 --output-json --compile --crate-name velc_stdio --crate-type lib --edition 2024 \
        -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 \
        --emit obj -D warnings standalone.rs -o "$kind.o" >verus.out 2>verus.err || rc=$?
    test "$rc" = 1
    test ! -e "$kind.o"
    python3 - "$line" <<'PY'
from pathlib import Path
import json
import re
import sys
s=Path('verus.err').read_text()
# Rust keeps source excerpts on numbered gutter rows; a C/Rust parameter
# named `error` is not a diagnostic. Match only compiler error headers.
error=re.compile(r'^\s*(?:(?:[^|:\n]+:\d+(?::\d+)?|[^|\s:]+):\s*)?(?:fatal\s+)?error(?:\[[^]]+\])?:')
expected=['error: postcondition not satisfied','error: aborting due to 1 previous error']
def exact(text):
    return [row for row in text.splitlines() if error.match(row)]==expected
assert exact(s)
assert exact(s+'\n86 | pub fn update_status(error:bool) {}\n')
for wrong in ('error[E0308]: type mismatch','wrong.c:4:8: error: bad C source',expected[0]):
    assert not exact(s+'\n'+wrong+'\n')
needle=rf'^error: postcondition not satisfied\n\s*--> seek_math\.rs:{int(sys.argv[1])}:[0-9]+$'
assert re.search(needle,s,re.M)
assert 'ensures r==(err==29 && (!named || fd_backed))' in s
summary=json.loads(Path('verus.out').read_text())['verification-results']
assert type(summary['errors']) is int and summary['errors']==1
assert not summary.get('success',False) and not summary['encountered-vir-error']
PY
done
echo 'PASS named reopen: non-ESPIPE and non-FD admission mutants rejected, no objects'
