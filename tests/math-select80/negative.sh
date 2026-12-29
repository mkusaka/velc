#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"; source tools/env.sh
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
printf '#![no_std]\npub mod select80;\n' >"$t/standalone.rs"
cp crates/velc-math/src/select80.rs "$t/"
sed -i "s/if (xs>>15==0)==(k==1) {1}else{2}/if (xs>>15==0)==(k==1) {2}else{1}/" "$t/select80.rs"
! cmp -s crates/velc-math/src/select80.rs "$t/select80.rs"
if verus --compile --crate-name velc_math --crate-type lib --edition 2024 \
     -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 \
     --emit obj -o "$t/mutant.o" "$t/standalone.rs" >"$t/report" 2>&1; then exit 1; fi
test ! -e "$t/mutant.o"
grep -Eq 'assertion failed|requires not satisfied|postcondition not satisfied' "$t/report"
echo 'PASS select80 wrong finite sign selection mutation rejected, no emitted object'
