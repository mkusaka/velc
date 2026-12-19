#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
d=${1:-$(mktemp -d)}
if [[ $# == 0 ]];then trap 'rm -rf -- "$d"' EXIT;fi
test -d "$d"
test ! -e "$d/mutant.o"
cp crates/velc-netdb/src/*.rs "$d/"
python3 - "$d/hostent.rs" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text()
old="Some((selected, 16))";new="Some((selected, 4))"
assert s.count(old)==1 and s.count("fn forward_route(")==1
idx=s.index("fn forward_route("); end=s.index("spec fn rounded_padding",idx)
assert old in s[idx:end]
p.write_text(s.replace(old,new))
PY
rc=0
verus --no-cheating --multiple-errors 0 --output-json --compile --crate-name velc_netdb --crate-type lib --edition 2024 \
 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit=obj -D warnings \
 "$d/standalone.rs" -o "$d/mutant.o" >"$d/result.json" 2>"$d/diagnostic.log" || rc=$?
printf '%s\n' "$rc" >"$d/exit"
test "$rc" = 1 && test ! -e "$d/mutant.o"
python3 - "$d" <<'PY'
import json,sys
from pathlib import Path
p=Path(sys.argv[1]);s=(p/'diagnostic.log').read_text()
j=json.loads((p/'result.json').read_text())['verification-results']
assert j['success'] is False and j['errors']==1 and not j['encountered-vir-error']
assert [l for l in s.splitlines() if l.startswith("error:")]==[
 "error: postcondition not satisfied","error: aborting due to 1 previous error"]
assert 'hostent.rs:' in s and 'requested == 10i32 ==> r == Some((10i32, 16usize))' in s
PY
echo "PASS live forward IPv6 width mutation rejected before object"
