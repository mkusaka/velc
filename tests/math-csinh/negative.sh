#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"; source tools/env.sh
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
source verification/stage_sources.sh
src=$(stage_verifier_sources "$t/source" cexp)
sed -i "s/let r=w^s;/let r=w;/" "$src/csinh.rs"
! cmp -s crates/velc-cexp/src/csinh.rs "$src/csinh.rs"
if verus --compile --crate-name velc_csinh --crate-type lib --edition 2024 \
     -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 \
     --emit obj -o "$t/mutant.o" "$src/standalone.rs" >"$t/report" 2>&1; then exit 1; fi
test ! -e "$t/mutant.o"
grep -Eq 'assertion failed|requires not satisfied|postcondition not satisfied' "$t/report"
echo 'PASS csinh wrong rotation sign mutation rejected, no emitted object'
