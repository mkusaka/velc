#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."; source tools/env.sh
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
printf '#![no_std]\npub mod fma80;\n' >"$d/standalone.rs"
cp crates/velc-math/src/fma80.rs "$d/"
sed -i 's/\.wrapping_sub(ez)/.wrapping_add(ez)/' "$d/fma80.rs"
! cmp -s crates/velc-math/src/fma80.rs "$d/fma80.rs"
if verus --compile --crate-name velc_math --crate-type lib --edition 2024 -Cpanic=abort \
    -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -o "$d/mutant.o" "$d/standalone.rs" >"$d/log" 2>&1; then exit 1; fi
test ! -e "$d/mutant.o"
grep -Eq 'assertion failed|postcondition not satisfied' "$d/log"
echo 'PASS fma80 wrong exponent spread rejected before object'
