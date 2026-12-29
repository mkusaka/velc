#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."; source tools/env.sh
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cp crates/velc-math/src/trig80.rs "$d/standalone.rs"
sed -i 's/^    (n as u32)\&1$/    ((n as u32)>>1)\&1/' "$d/standalone.rs"
! cmp -s crates/velc-math/src/trig80.rs "$d/standalone.rs"
if verus --compile --crate-name velc_trig80 --crate-type lib --edition 2024 \
    -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj \
    -o "$d/mutant.o" "$d/standalone.rs" >"$d/log" 2>&1; then exit 1; fi
test ! -e "$d/mutant.o"
grep -q 'postcondition not satisfied' "$d/log"
echo 'PASS tan80 wrong compensated-cotangent selector rejected before object'
