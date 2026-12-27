#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
source "$ROOT/verification/stage_sources.sh"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
for m in input-limit negative-split; do
    work=$(stage_verifier_sources "$d/$m" posix)
    at=$(python3 - "$work/checks.rs" "$m" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]); s=p.read_text()
fn,old,new,anchor,col={
    "input-limit":("adjtime_plan","if sec > 1000 || usec > 1_000_000_000 {",
       "if sec > 999 || usec > 1_000_000_000 {",
       "        !query ==> (r.is_some() <==> sec <= 1000 && usec <= 1_000_000_000",9),
    "negative-split":("adjtime_split","999_999 - magnitude % 1_000_000",
       "999_998 - magnitude % 1_000_000","    ensures 0 <= r.1 < 1_000_000,",13),
}[sys.argv[2]]
assert s.count("pub fn "+fn+"(")==s.count(old)==s.count(anchor)==1 and new not in s
start=s.index("pub fn "+fn+"(")
assert start<s.index(anchor)<s.index(old)
print(f"{s[:s.index(anchor)].count(chr(10))+1}:{col}")
p.write_text(s.replace(old,new))
PY
)
    rc=0
    test ! -e "$work/invalid.o"
    verus --multiple-errors 0 --compile --crate-name velc_posix --crate-type lib --edition 2024 \
        -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit=obj -D warnings \
        "$work/standalone.rs" -o "$work/invalid.o" >"$work/log" 2>&1 || rc=$?
    test "$rc" = 1
    test ! -e "$work/invalid.o"
    python3 - "$work/log" "$work/checks.rs:$at" <<'PY'
from pathlib import Path
import re,sys
s=Path(sys.argv[1]).read_text()
assert re.findall(r"^error.*$",s,re.M)==[
    "error: postcondition not satisfied","error: aborting due to 1 previous error"]
assert re.search(r"^error: postcondition not satisfied\n[ \t]*--> "+re.escape(sys.argv[2])+r"$",s,re.M)
assert re.search(r"^verification results:: \d+ verified, 1 errors$",s,re.M)
PY
done
echo "PASS adjtime exact input-limit and negative-split proof mutations rejected before object"
