#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
for mode in reserve alias errno; do
  d="$t/$mode"; mkdir "$d"; cp crates/velc-netdb/src/*.rs "$d/"
  case $mode in
    reserve) sed -i 's/let need=after+name+1+8+w;/let need=after+name+1+7+w;/' "$d/hostent.rs";;
    alias) sed -i 's/if copy_alias{Some(after)}/if copy_alias{Some(after-1)}/' "$d/hostent.rs";;
    errno) sed -i 's/        -11=>(errno,3),/        -11=>(0,3),/' "$d/hostent.rs";;
  esac
  if cmp -s crates/velc-netdb/src/hostent.rs "$d/hostent.rs"; then exit 1; fi
  if verus --output-json --compile --crate-name velc_netdb --crate-type lib --edition 2024 \
     -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings \
     "$d/standalone.rs" -o "$d/mutant.o" >"$d/receipt.json" 2>"$d/verifier.err"; then
    echo "unexpected verification for $mode" >&2; exit 1
  fi
  test ! -e "$d/mutant.o"
  grep -F 'postcondition not satisfied' "$d/verifier.err" >/dev/null
  grep -F 'hostent.rs:' "$d/verifier.err" >/dev/null
  python3 - "$d/receipt.json" <<'PY'
import json,sys
d=json.load(open(sys.argv[1]))["verification-results"]
assert d["success"] is False and d["errors"]>0 and not d["encountered-vir-error"]
PY
  echo "PASS hidden hostent $mode proof rejected before object emission"
done
