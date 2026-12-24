#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
scratch=$(mktemp -d); trap 'rm -rf -- "$scratch"' EXIT
src=crates/velc-cryptsha256/src
for kind in rounds key salt output; do
 d="$scratch/$kind"; mkdir "$d"; cp "$src/constants.rs" "$d/"
 contract=$(python3 - "$kind" "$src/standalone.rs" "$d/standalone.rs" <<'PY'
from pathlib import Path
import sys
old,new,name={
 'rounds':('Some(1000) }','Some(1001) }','rounds_plan'),
 'key':('        count <= 256\n','        count < 256\n','key_count'),
 'salt':('        count < 16\n','        count <= 16\n','salt_slot'),
 'output':('Some(count + 1) }','Some(count + 2) }','output_step'),
}[sys.argv[1]]
s=Path(sys.argv[2]).read_text()
assert s.count(old)==1 and new not in s and s.count('fn '+name+'(')==1
p=s.index('fn '+name+'(')
old_at=s.index(old)
assert p<old_at and 'fn ' not in s[p+3:old_at]
Path(sys.argv[3]).write_text(s.replace(old,new))
expected={
 'rounds':'n < 1000 ==> r == Some(1000u32),',
 'key':'ensures r == (count <= 256),',
 'salt':'ensures r == (count < 16),',
 'output':'ensures count < 79 ==> r == Some((count + 1) as usize),',
}[sys.argv[1]]
assert s.count(expected)==1
at=s.index(expected)
assert p<at<old_at
print(s[:at].count(chr(10))+1)
PY
 )
 test ! -e "$d/rejected.o"
 rc=0
 verus --no-cheating --compile --crate-name velc_cryptsha256 --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings --multiple-errors 0 "$d/standalone.rs" -o "$d/rejected.o" >"$d/log" 2>&1 || rc=$?
 test "$rc" = 1
 test ! -e "$d/rejected.o"
 test "$(grep -c '^error: postcondition not satisfied' "$d/log")" = 1
 test "$(grep -c '^error: ' "$d/log")" = 2
 grep -E "standalone\.rs:$contract:[0-9]+" "$d/log"
 echo "legacy sha256 $kind: intended postcondition rejected; no object"
done
