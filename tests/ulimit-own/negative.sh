#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
t=$(mktemp -d);trap 'rm -rf -- "$t"' EXIT
for case in block_unit command; do
 d="$t/$case";mkdir "$d";cp crates/velc-procfd/src/*.rs "$d/"
 sed -i "s|\.\./\.\./velc-|$ROOT/crates/velc-|" "$d/standalone.rs"
 case $case in
  block_unit) sed -i 's/let r = low\*512;/let r = low*511;/' "$d/ulimit.rs";;
  command) sed -i 's/^{cmd==UL_SETFSIZE}$/{cmd!=UL_SETFSIZE}/' "$d/ulimit.rs";;
 esac
 if cmp -s crates/velc-procfd/src/ulimit.rs "$d/ulimit.rs";then exit 1;fi
 if verus --output-json --compile --crate-name velc_procfd --crate-type lib --edition 2024 \
     -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings \
     "$d/standalone.rs" -o "$d/wrong.o" >"$d/receipt.json" 2>"$d/diagnostic";then
   echo "unexpected verification of $case" >&2;exit 1
 fi
 test ! -e "$d/wrong.o"
 grep -Eq 'postcondition not satisfied|assertion failed|precondition not satisfied' "$d/diagnostic"
 grep -F 'ulimit.rs:' "$d/diagnostic" >/dev/null
 python3 - "$d/receipt.json" <<'PY'
import json,sys
v=json.load(open(sys.argv[1]))["verification-results"]
assert v["success"] is False and v["errors"] > 0 and not v["encountered-vir-error"]
PY
 echo "PASS ulimit $case proof rejected before object emission"
done
