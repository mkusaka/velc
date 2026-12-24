#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
cp crates/velc-regex/src/*.rs "$t/"
sed -i 's/(b % 64) as u32/(b % 32) as u32/' "$t/standalone.rs"
if verus --output-json --compile --crate-name velc_regex --crate-type lib --edition 2024 \
    -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings \
    "$t/standalone.rs" -o "$t/wrong.o" >"$t/result.json" 2>"$t/errors"; then
    echo 'unexpected verifier success' >&2; exit 1
fi
test ! -e "$t/wrong.o"
grep -F 'postcondition not satisfied' "$t/errors" >/dev/null
echo 'PASS corrupted byte-index arithmetic refused before object emission'
