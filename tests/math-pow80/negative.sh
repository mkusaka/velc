#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."; source tools/env.sh
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cp crates/velc-pow80/src/* "$d/"
sed -i 's/32-m/31-m/' "$d/standalone.rs"
! cmp -s crates/velc-pow80/src/standalone.rs "$d/standalone.rs"
if verus --compile --crate-name velc_pow80 --crate-type lib --edition 2024 -Cpanic=abort \
    -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -o "$d/mutant.o" "$d/standalone.rs" >"$d/log" 2>&1; then exit 1; fi
test ! -e "$d/mutant.o"
grep -Eq 'assertion failed|postcondition not satisfied' "$d/log"
echo 'PASS pow80 wrong antilog index rejected before object'
