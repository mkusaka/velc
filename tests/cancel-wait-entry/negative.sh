#!/usr/bin/env bash
# Check the same source and flags as the standard wait owner. In particular,
# preexisting C11 section attributes are subject to verification/static.py.
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
work=$(mktemp -d); trap 'rm -rf -- "$work"' EXIT
cp "$ROOT"/crates/velc-wait/src/*.rs "$work/"
cd "$work"
# The unchanged source for comparison: the library of "work.sh suites" has no proof report.
verus --output-json --compile --crate-name velc_wait --crate-type lib --edition 2024 \
    -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings \
    standalone.rs -o good.o >good.json
python3 - <<'PY'
from pathlib import Path
p=Path("standalone.rs")
s=p.read_text()
a="if let Some(ns)=nanos {timespec_error(0,ns)}"
assert s.count(a)==1
p.write_text(s.replace(a, "if let Some(ns)=nanos {if ns==1000000000 {0} else {timespec_error(0,ns)}}"))
PY
rc=0
verus --output-json --compile --crate-name velc_wait --crate-type lib --edition 2024 \
    -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings \
    standalone.rs -o bad.o >negative.json 2>negative.err || rc=$?
test "$rc" = 1 && test ! -e bad.o
python3 - <<'PY'
import json,pathlib,re,sys
text=pathlib.Path("standalone.rs").read_text()
line=text[:text.index(" ensures code==if !owner_ok")].count("\n")+1
diag=pathlib.Path("negative.err").read_text()
assert diag.count("error: postcondition not satisfied")==1 and f"standalone.rs:{line}:" in diag
assert len(re.findall(r"^error:",diag,flags=re.M))==2 and "aborting due to 1 previous error" in diag
def result(p): return json.loads(pathlib.Path(p).read_text())["verification-results"]
pos=result("good.json");neg=result("negative.json")
assert pos["success"] and pos["errors"]==0 and pos["is-verifying-entire-crate"]
assert not neg["success"] and not neg["encountered-vir-error"] and neg["is-verifying-entire-crate"]
assert neg["errors"]==1 and neg["verified"]+1==pos["verified"]
PY
echo 'PASS cond entry deadline upper-bound proof mutation: exact rejection and no object'
