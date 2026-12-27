#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
source "$ROOT/verification/stage_sources.sh"
t=$(mktemp -d);trap 'rm -rf -- "$t"' EXIT
for case in spill wrong_query wrong_eacces; do
 d=$(stage_verifier_sources "$t/$case" thread_meta)
 case $case in
  spill) sed -i 's/if n>19 {19}/if n>19 {20}/' "$d/nice.rs";;
  wrong_query) sed -i 's/{(-39\.\.=39)\.contains(\&inc)}/{(-40..=39).contains(\&inc)}/' "$d/nice.rs";;
  wrong_eacces) sed -i 's/^{if e==13 {1}else{e}}$/{if e==13 {13}else{e}}/' "$d/nice.rs";;
 esac
 if cmp -s crates/velc-thread_meta/src/nice.rs "$d/nice.rs";then exit 1;fi
 if verus --output-json --compile --crate-name velc_thread_meta --crate-type lib --edition 2024 \
     -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings \
     "$d/standalone.rs" -o "$d/wrong.o" >"$d/receipt.json" 2>"$d/diagnostic";then
   echo "unexpected verification of $case" >&2;exit 1
 fi
 test ! -e "$d/wrong.o"
 grep -F 'postcondition not satisfied' "$d/diagnostic" >/dev/null
 grep -F 'nice.rs:' "$d/diagnostic" >/dev/null
 python3 - "$d/receipt.json" <<'PY'
import json,sys
v=json.load(open(sys.argv[1]))["verification-results"]
assert v["success"] is False and v["errors"] > 0 and not v["encountered-vir-error"]
PY
 echo "PASS nice $case proof rejected before object emission"
done
