#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname "$0")" && pwd)
source "$here/../../tools/env.sh"
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
cp -r "$ROOT/crates/velc-stdio/src/." "$t/"
cd "$t"
line=$(python3 - wide_streams.rs <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]); s=p.read_text()
old='else {Some(used+n)}'
new='else {Some(used+(if n>1{n-1}else{n}))}'
mark='r.is_some() ==> used<=r.unwrap()<=cap && r.unwrap()==used as int+n'
assert s.count(old)==1 and s.count(mark)==1 and new not in s
p.write_text(s.replace(old,new,1))
print(s.count('\n',0,s.index(mark))+1)
PY
)
test ! -e wrong.o
rc=0
verus --multiple-errors 0 --compile --crate-name velc_stdio --crate-type lib --edition 2024 \
    -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 \
    --emit obj -D warnings standalone.rs -o wrong.o >verus.out 2>verus.err || rc=$?
test "$rc" = 1
test ! -e wrong.o
python3 - "$line" <<'PY'
from pathlib import Path
import re
import sys
s=Path('verus.err').read_text()
assert re.findall(r'^error[^\n]*',s,re.M)==[
    'error: postcondition not satisfied',
    'error: aborting due to 1 previous error',
]
needle=rf'^error: postcondition not satisfied\n\s*--> wide_streams\.rs:{int(sys.argv[1])}:[0-9]+$'
assert re.search(needle,s,re.M)
assert 'r.unwrap()==used as int+n' in s
assert 'Some(used+(if n>1{n-1}else{n}))' in s
summary=Path('verus.out').read_text().strip()
assert re.fullmatch(r'verification results:: [0-9]+ verified, 1 errors',summary)
PY
echo 'PASS fputws: bounded short-end mutant rejected at exact interval postcondition, no object'
