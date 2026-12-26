#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
test "$#" -le 1
if [[ $# == 1 ]]; then
    d=$(realpath -- "$1")
    test -d "$d" && test -z "$(ls -A -- "$d")"
else
    d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
fi
cp crates/velc-netdb/src/*.rs "$d/"
sed -i "s|\.\./\.\./velc-|$ROOT/crates/velc-|" "$d/standalone.rs"
line=$(python3 - "$d/hostent.rs" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1])
s=p.read_text()
old='if cap <= name { None } else { Some((addr_list, aliases, data, name)) }'
new=old.replace('<=','<')
clause='r.is_some() == (cap as int > rounded_padding(addr) + 32 + width as int)'
anchor='fn reverse_layout('
assert s.count(old)==s.count(clause)==s.count(anchor)==1 and new not in s
assert s.index(anchor)<s.index(clause)<s.index(old)<s.index('fn reverse_name_fits(')
p.write_text(s.replace(old,new,1))
print(s.count('\n',0,s.index(clause))+1)
PY
)
rc=0
verus --output-json --crate-name velc_netdb --crate-type lib --edition 2024 \
    -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 -D warnings \
    --multiple-errors 0 --compile --emit obj "$d/standalone.rs" -o "$d/invalid.o" \
    >"$d/stdout" 2>"$d/stderr" || rc=$?
printf '%s\n' "$rc" >"$d/exit"
test "$rc" = 1 && test ! -e "$d/invalid.o"
python3 - "$d" "$line" <<'PY'
import json,re,sys
from pathlib import Path
d,line=Path(sys.argv[1]),sys.argv[2]
r=json.loads((d/'stdout').read_text())['verification-results']
assert r['success'] is False and r['errors']==1 and not r['encountered-vir-error']
rows=(d/'stderr').read_text().splitlines()
failure=re.compile(r'(?i)^\s*(?:fatal\s+)?error(?:\[[^]]+\])?:')
assert [l for l in rows if failure.match(l)]==[
    'error: postcondition not satisfied','error: aborting due to 1 previous error']
assert sum(l.strip()==f'--> {d}/hostent.rs:{line}:9' for l in rows)==1
assert sum('r.is_some() == (cap as int > rounded_padding(addr) + 32 + width as int)' in l for l in rows)==1
PY
echo 'PASS live reverse hostent strict boundary mutation rejected before object'
