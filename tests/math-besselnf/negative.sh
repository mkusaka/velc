#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."; source tools/env.sh
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
for mutation in order phase; do
 cp crates/velc-besseln/src/* "$d/"
 if [[ $mutation == order ]]; then
   sed -i 's/m > 8 { 8 }/m > 8 { 9 }/' "$d/standalone.rs"
 else
   sed -i 's/if sign == 1 && n & 1 == 1/if sign == 1 \&\& n \& 1 == 0/' "$d/standalone.rs"
 fi
 ! cmp -s crates/velc-besseln/src/standalone.rs "$d/standalone.rs"
 if verus --compile --crate-name velc_besseln --crate-type lib --edition 2024 -Cpanic=abort \
     -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -o "$d/mutant.o" "$d/standalone.rs" >"$d/log" 2>&1; then exit 1; fi
 test ! -e "$d/mutant.o"
 grep -Eq 'assertion failed|postcondition not satisfied|requires not satisfied|overflow' "$d/log"
done
echo 'PASS besselnf wrong tiny bound and parity mutations rejected before object'
