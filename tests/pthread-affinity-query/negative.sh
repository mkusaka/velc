#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
work=$(mktemp -d); trap 'rm -rf -- "$work"' EXIT
source "$ROOT/verification/stage_sources.sh"
# As the build does: the unit contains the lock, whose futex contracts are in
# the trust ledger, so --no-cheating would refuse it before any proof.
for name in offset errno; do
    cd "$(stage_verifier_sources "$work/$name" thread_meta)"
    # The unchanged source for comparison: the library of "work.sh suites" has no proof report.
    verus --output-json --compile --crate-name velc_thread_meta --crate-type lib \
        --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj \
        -D warnings standalone.rs -o good.o >good.json
    test -s good.o
    python3 -E - "$name" <<'PY'
from pathlib import Path
import sys
p=Path("standalone.rs")
s=p.read_text()
a,b=("Some(fill)=>Ok((raw,fill))","Some(fill)=>Ok((0,fill))") if sys.argv[1]=="offset" else ("usize::MAX-((e as usize)-1)","usize::MAX-(e as usize)")
assert s.count(a)==1
p.write_text(s.replace(a,b))
PY
    rc=0
    verus --output-json --compile --crate-name velc_thread_meta --crate-type lib \
        --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj \
        -D warnings standalone.rs -o bad.o >bad.json 2>bad.err || rc=$?
    test "$rc" = 1
    test ! -e bad.o
    python3 -E - "$name" <<'PY'
import json, pathlib, re, sys
diag=pathlib.Path("bad.err").read_text()
src=pathlib.Path("standalone.rs").read_text()
contract="ensures if raw>=usize::MAX-4094" if sys.argv[1]=="offset" else "ensures r as int==if e<=0"
line=src[:src.index(contract)].count("\n")+1
assert diag.count("error: postcondition not satisfied")==1 and f"standalone.rs:{line}:" in diag,diag
assert len(re.findall(r"^error:",diag,flags=re.M))==2 and "aborting due to 1 previous error" in diag
def res(p):return json.loads(pathlib.Path(p).read_text())["verification-results"]
pos=res("good.json");neg=res("bad.json")
assert pos["success"] and pos["is-verifying-entire-crate"] and pos["errors"]==0 and pos["verified"]>0
assert not neg["success"] and not neg["encountered-vir-error"] and neg["is-verifying-entire-crate"]
assert neg["verified"]+1==pos["verified"] and neg["errors"]==1
PY
    echo "PASS affinity-query $name mutation (exact rejection and no object)"
done
