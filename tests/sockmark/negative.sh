#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
for case in wrong_status wrong_value; do
  d="$t/$case";mkdir "$d";cp crates/velc-net_unit/src/*.rs "$d/"
  sed -i "s|\.\./\.\./velc-|$ROOT/crates/velc-|" "$d/standalone.rs"
  case $case in
    wrong_status) sed -i 's/{ if status<0 {-1} else {mark} }/{ if status<=0 {-1} else {mark} }/' "$d/sockmark.rs";;
    wrong_value) sed -i 's/{ if status<0 {-1} else {mark} }/{ if status<0 {-1} else {0} }/' "$d/sockmark.rs";;
  esac
  if cmp -s crates/velc-net_unit/src/sockmark.rs "$d/sockmark.rs"; then exit 1; fi
  if verus --output-json --compile --crate-name velc_net_unit --crate-type lib --edition 2024 \
      -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings \
      "$d/standalone.rs" -o "$d/wrong.o" >"$d/receipt.json" 2>"$d/diagnostic"; then
      echo "unexpected proof success: $case" >&2;exit 1
  fi
  test ! -e "$d/wrong.o"
  grep -F 'postcondition not satisfied' "$d/diagnostic" >/dev/null
  grep -F 'sockmark.rs:' "$d/diagnostic" >/dev/null
  python3 - "$d/receipt.json" <<'PY'
import json, sys
r=json.load(open(sys.argv[1]))["verification-results"]
assert r["success"] is False and r["errors"]>0 and not r["encountered-vir-error"]
PY
  echo "PASS sockatmark $case proof rejected before object"
done
