#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
tmp=$(mktemp -d); trap 'rm -rf -- "$tmp"' EXIT
log="${1:-$tmp/log}"; mkdir -p "$log";log=$(realpath "$log")
mkdir -p "$log"
source verification/stage_sources.sh
for case in omit-bit bypass-module ignore-invalid budget-overrun; do
 own=$(stage_verifier_sources "$tmp/$case" loader)
 python3 - "$own/binding.rs" "$case" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text();case=sys.argv[2]
if case=="omit-bit":
 k='    mark_filter_bit(bits,b);';v='    /* Omit the second exact membership bit. */'
elif case=="bypass-module":
 k='    if f.applies_to(m) && !f.may(hash) {';v='    if !f.may(hash) {'
elif case=="ignore-invalid":
 k='''            let Some(n)=(unsafe {name_at(m.names,s.name)}) else {return None;};
            let Some(left)=filter_budget'''
 v='''            let Some(n)=(unsafe {name_at(m.names,s.name)}) else {index+=1;continue;};
            let Some(left)=filter_budget'''
else:
 k='    if bytes<=remaining {Some(remaining-bytes)} else {None}'
 v='    if bytes<=remaining {Some(remaining)} else {None}'
assert s.count(k)==1,(case,s.count(k));p.write_text(s.replace(k,v))
PY
 ! cmp -s "$own/binding.rs" crates/velc-loader/src/binding.rs
 rc=0
 verus --output-json --verify-module binding --compile --crate-name velc_loader --crate-type lib \
  --edition 2024 -Cpanic=abort --emit obj -o "$tmp/$case.o" "$own/standalone.rs" \
  >"$log/$case.json" 2>"$log/$case.txt" || rc=$?
 test "$rc" -eq 1; test ! -e "$tmp/$case.o"
 python3 - "$log/$case.json" "$log/$case.txt" "$case" <<'PY'
import json,sys
from pathlib import Path
proof=json.loads(Path(sys.argv[1]).read_text())["verification-results"]
diagnostic=Path(sys.argv[2]).read_text();case=sys.argv[3]
assert proof["verified"]>0 and proof["errors"]>=1 and not proof["encountered-vir-error"]
needle={"omit-bit":"postcondition not satisfied",
        "bypass-module":"precondition not satisfied",
        "ignore-invalid":"invariant not satisfied",
        "budget-overrun":"postcondition not satisfied"}[case]
assert needle in diagnostic,(needle,diagnostic)
assert "binding.rs:" in diagnostic
PY
 printf 'PASS %s: actual proof obligation rejected the mutated owner before object emission\n' "$case"
done
