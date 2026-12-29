#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"; source tools/env.sh
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
printf '#![no_std]\npub mod hyper80;\n' >"$t/standalone.rs"
cp crates/velc-math/src/hyper80.rs "$t/"
python3 - "$t/hyper80.rs" <<'PYM'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text()
k="w>0x8c9f53d5 {if e>=0x4004"
assert s.count(k)==2
i=s.rindex(k)
p.write_text(s[:i]+s[i:].replace(k,k.replace("w>","w>="),1))
PYM
! cmp -s crates/velc-math/src/hyper80.rs "$t/hyper80.rs"
if verus --compile --crate-name velc_math --crate-type lib --edition 2024 \
     -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 \
     --emit obj -o "$t/mutant.o" "$t/standalone.rs" >"$t/report" 2>&1; then exit 1; fi
test ! -e "$t/mutant.o"
grep -Eq 'assertion failed|requires not satisfied|postcondition not satisfied' "$t/report"
echo 'PASS hyper80 wrong significand cutoff mutation rejected, no emitted object'
