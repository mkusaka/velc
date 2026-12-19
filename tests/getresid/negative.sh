#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
cp crates/velc-identity/src/*.rs "$t/"
sed -i 's/ReadId::Group => 120,/ReadId::Group => 118,/' "$t/standalone.rs"
cmp -s "$t/standalone.rs" crates/velc-identity/src/standalone.rs && { echo 'no mutation' >&2; exit 1; }
if verus --output-json --compile --crate-name velc_identity --crate-type lib --edition 2024 \
   -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings \
   "$t/standalone.rs" -o "$t/mutant.o" >"$t/result.json" 2>"$t/errors"; then
    echo 'unexpected verification of incorrect identity syscall' >&2; exit 1
fi
test ! -e "$t/mutant.o"
grep -F 'postcondition not satisfied' "$t/errors" >/dev/null
echo 'PASS changed credential syscall selector refused before object emission'
