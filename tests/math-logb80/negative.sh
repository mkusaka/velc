#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"
source tools/env.sh
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
cp crates/velc-logb80/src/{standalone.rs,logb80.S} "$t/"
sed -i 's/let out=p as i32-16445;/let out=p as i32-16444;/' "$t/standalone.rs"
! cmp -s crates/velc-logb80/src/standalone.rs "$t/standalone.rs"
if verus --compile --crate-name velc_logb80 --crate-type lib --edition 2024 \
  -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 \
  --emit obj -o "$t/mutant.o" "$t/standalone.rs" >"$t/report" 2>&1; then exit 1; fi
test ! -e "$t/mutant.o"
grep -Eq 'requires not satisfied|postcondition not satisfied|assertion failed' "$t/report"
echo 'PASS logb80 intentional proof failure, no emitted object'
