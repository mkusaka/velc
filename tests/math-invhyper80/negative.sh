#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"; source tools/env.sh
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
cp crates/velc-invhyper80/src/{standalone.rs,invhyper80.S} "$t/"
sed -i "s/if e>=0x03fe {3}/if e>=0x3ffe {3}/" "$t/standalone.rs"
! cmp -s crates/velc-invhyper80/src/standalone.rs "$t/standalone.rs"
if verus --compile --crate-name velc_invhyper80 --crate-type lib --edition 2024 \
     -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 \
     --emit obj -o "$t/mutant.o" "$t/standalone.rs" >"$t/report" 2>&1; then exit 1; fi
test ! -e "$t/mutant.o"
grep -Eq 'assertion failed|requires not satisfied|postcondition not satisfied' "$t/report"
echo 'PASS invhyper80 wrong binary80 exponent route mutation rejected, no emitted object'
