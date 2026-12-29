#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"
source tools/env.sh
t=$(mktemp -d)
trap 'rm -rf -- "$t"' EXIT
printf '#![no_std]\npub mod fma64;\n' >"$t/standalone.rs"
cp crates/velc-math/src/fma64.rs "$t/"
sed -i 's/let r=q|sticky;/let r=q;/' "$t/fma64.rs"
! cmp -s crates/velc-math/src/fma64.rs "$t/fma64.rs"
if verus --compile --crate-name velc_math --crate-type lib --edition 2024 \
   -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 \
   --emit obj -o "$t/mutant.o" "$t/standalone.rs" >"$t/report" 2>&1; then exit 1; fi
test ! -e "$t/mutant.o"
grep -Eq 'requires not satisfied|postcondition not satisfied|assertion not satisfied|assertion failed' "$t/report"
echo 'PASS fma dropped sticky mutation rejected, no emitted object'
printf '#![no_std]\npub mod fma64;\n' >"$t/standalone.rs"
cp crates/velc-math/src/fma64.rs "$t/"
sed -i '/(r as int)\*(pow2(s as nat) as int)-(pow2(s as nat) as int) < (x as int),/a\     (r as int)*(pow2(s as nat) as int) <= x as int,' "$t/fma64.rs"
! cmp -s crates/velc-math/src/fma64.rs "$t/fma64.rs"
if verus --compile --crate-name velc_math --crate-type lib --edition 2024 \
  -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 \
  --emit obj -o "$t/downward.o" "$t/standalone.rs" >"$t/downward.log" 2>&1; then exit 1; fi
test ! -e "$t/downward.o"
grep -q 'postcondition not satisfied' "$t/downward.log"
echo 'PASS fma incorrect one-sided alignment bound rejected, no emitted object'
