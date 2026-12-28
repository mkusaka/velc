#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"; source tools/env.sh
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
printf '#![no_std]\npub mod significand;\n' >"$t/standalone.rs"
cp crates/velc-math/src/significand.rs "$t/"
sed -i "s/if e==i32::MIN {e}/if e==i32::MIN {0}/" "$t/significand.rs"
! cmp -s crates/velc-math/src/significand.rs "$t/significand.rs"
if verus --compile --crate-name velc_math --crate-type lib --edition 2024 \
     -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 \
     --emit obj -o "$t/mutant.o" "$t/standalone.rs" >"$t/report" 2>&1; then exit 1; fi
test ! -e "$t/mutant.o"
grep -Eq 'assertion failed|requires not satisfied|postcondition not satisfied' "$t/report"
echo 'PASS significand wrong sentinel exponent mutation rejected, no emitted object'
