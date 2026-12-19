#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."; source tools/env.sh
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cp crates/velc-lgammal/src/* "$d/"
sed -i 's/let t = ((se as u32) << 16) | ((m >> 48)/let t = ((se as u32) << 16) | ((m >> 49)/' "$d/standalone.rs"
! cmp -s crates/velc-lgammal/src/standalone.rs "$d/standalone.rs"
if verus --compile --crate-name velc_lgammal --crate-type lib --edition 2024 -Cpanic=abort \
    -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -o "$d/mutant.o" "$d/standalone.rs" >"$d/log" 2>&1; then exit 1; fi
test ! -e "$d/mutant.o"
grep -Eq 'assertion failed|postcondition not satisfied|requires not satisfied' "$d/log"
echo 'PASS lgammal wrong binary80 input tag rejected before object'
