#!/bin/bash
set -euo pipefail;source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";source verification/stage_sources.sh
t=$(mktemp -d);trap 'rm -rf "$t"' EXIT
for which in selector payload;do
 work=$(stage_verifier_sources "$t/$which" posix)
 python3 - "$work/checks.rs" "$which" <<'PY'
from pathlib import Path as P
import sys
p=P(sys.argv[1]);s=p.read_text();old=' (if flags==0{264}else{316},oldfd as usize,old,newfd as usize,new,flags as usize)'
assert s.count(old)==1
p.write_text(s.replace(old,old.replace('if flags==0','if flags!=0') if sys.argv[2]=='selector' else old.replace('newfd as usize,new,flags','newfd as usize,old,flags')))
PY
 if verus --compile --crate-name velc_posix --crate-type lib --edition 2024 --verify-only-module checks --verify-function rename_plan --emit obj -o "$t/mutant.o" "$work/standalone.rs" >"$t/$which.log" 2>&1;then exit 1;fi
 test ! -e "$t/mutant.o";grep -Fq 'postcondition not satisfied' "$t/$which.log"
done
echo 'PASS renameat2 actual route and destination-address mutations rejected'
