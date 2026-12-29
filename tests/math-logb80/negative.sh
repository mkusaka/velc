#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"
source tools/env.sh
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
printf '#![no_std]\npub mod logb80;\n' >"$t/standalone.rs"
cp crates/velc-math/src/logb80.rs "$t/"
sed -i 's/let out=p as i32-16445;/let out=p as i32-16444;/' "$t/logb80.rs"
! cmp -s crates/velc-math/src/logb80.rs "$t/logb80.rs"
if verus --compile --crate-name velc_math --crate-type lib --edition 2024 \
  -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 \
  --emit obj -o "$t/mutant.o" "$t/standalone.rs" >"$t/report" 2>&1; then exit 1; fi
test ! -e "$t/mutant.o"
grep -Eq 'requires not satisfied|postcondition not satisfied|assertion failed' "$t/report"
echo 'PASS logb80 intentional proof failure, no emitted object'
