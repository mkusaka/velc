#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"
source tools/env.sh
t=$(mktemp -d)
trap 'rm -rf -- "$t"' EXIT
printf '#![no_std]\npub mod fmaf;\n' >"$t/standalone.rs"
cp crates/velc-math/src/fmaf.rs "$t/"
sed -i 's/let r=if inc {bits+1}else{bits-1};/let r=if inc {bits-1}else{bits+1};/' "$t/fmaf.rs"
! cmp -s crates/velc-math/src/fmaf.rs "$t/fmaf.rs"
if verus --compile --crate-name velc_math --crate-type lib --edition 2024 \
   -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 \
   --emit obj -o "$t/mutant.o" "$t/standalone.rs" >"$t/report" 2>&1; then exit 1; fi
test ! -e "$t/mutant.o"
grep -Eq 'requires not satisfied|postcondition not satisfied|assertion failed' "$t/report"
echo 'PASS fmaf intentional proof failure, no emitted object'
printf '#![no_std]\npub mod fmaf;\n' >"$t/standalone.rs"
cp crates/velc-math/src/fmaf.rs "$t/"
sed -i 's/^ (x,y)$/ (x,y^0x80000000)/' "$t/fmaf.rs"
! cmp -s crates/velc-math/src/fmaf.rs "$t/fmaf.rs"
if verus --compile --crate-name velc_math --crate-type lib --edition 2024 \
   -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 \
   --emit obj -o "$t/mutant.o" "$t/standalone.rs" >"$t/report" 2>&1; then exit 1; fi
test ! -e "$t/mutant.o"
grep -Eq 'requires not satisfied|postcondition not satisfied|assertion failed' "$t/report"
echo 'PASS fmaf product operand mutation rejected, no emitted object'
