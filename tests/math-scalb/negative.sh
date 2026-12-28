#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"; source tools/env.sh
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
printf '#![no_std]\npub mod scalb;\n' >"$t/standalone.rs"
cp crates/velc-math/src/scalb.rs "$t/"
sed -i "s/if xx>inf||ff>inf {0}/if xx>inf||ff>inf {1}/" "$t/scalb.rs"
! cmp -s crates/velc-math/src/scalb.rs "$t/scalb.rs"
if verus --compile --crate-name velc_math --crate-type lib --edition 2024 \
     -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 \
     --emit obj -o "$t/mutant.o" "$t/standalone.rs" >"$t/report" 2>&1; then exit 1; fi
test ! -e "$t/mutant.o"
grep -Eq 'assertion failed|requires not satisfied|postcondition not satisfied' "$t/report"
echo 'PASS scalb wrong NaN route mutation rejected, no emitted object'
