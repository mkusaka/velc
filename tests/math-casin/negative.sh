#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."; source tools/env.sh
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cp crates/velc-cexp/src/* "$d/"
sed -i 's/let r=(bits as i64)<0;/let r=bits!=0;/' "$d/casin.rs"
! cmp -s crates/velc-cexp/src/casin.rs "$d/casin.rs"
if verus --compile --crate-name velc_cexp --crate-type lib --edition 2024 -Cpanic=abort \
   -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -o "$d/mutant.o" "$d/standalone.rs" >"$d/log" 2>&1; then exit 1; fi
test ! -e "$d/mutant.o"
grep -Eq ' requires not satisfied|assertion failed|postcondition not satisfied' "$d/log"
echo 'PASS casin signed-zero cut mutation rejected before object'
