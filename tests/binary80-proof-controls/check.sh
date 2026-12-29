#!/bin/bash
# From the tested source root: bash tests/binary80-proof-controls/check.sh
set -euo pipefail
source tools/env.sh
tmp=$(mktemp -d);trap 'rm -rf -- "$tmp"' EXIT
for family in decomp80 round80;do
 out="$tmp/$family";mkdir "$out"
 if [[ $family == decomp80 ]]; then
  printf '#![no_std]\npub mod decomp80;\n' > "$out/standalone.rs"
  cp crates/velc-math/src/decomp80.rs "$out/"
  source_file=decomp80.rs
 else
  cp crates/velc-round80/src/{standalone.rs,round80.S} "$out/"
  source_file=standalone.rs
 fi
 python3 - "$family" "$out/$source_file" <<'MUT'
from pathlib import Path
import sys
p=Path(sys.argv[2]);s=p.read_text()
o,n={"decomp80":("let s=(se&0x8000)|0x3ffe;","let s=(se&0x8000)|0x3fff;"),"round80":("let r=(sw as u32|mx)&32!=0;","let r=(sw as u32&mx)&32!=0;")}[sys.argv[1]]
assert s.count(o)==1;p.write_text(s.replace(o,n))
MUT
 if verus --no-cheating --compile --crate-name "velc_$family" --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -o "$out/mutant.o" "$out/standalone.rs" >"$out/diagnosis.log" 2>&1;then echo 'unexpected successful mutant' >&2;exit 1;fi
 test ! -e "$out/mutant.o";grep -Eq '(requires not satisfied|postcondition not satisfied|assertion failed)' "$out/diagnosis.log" || { cat "$out/diagnosis.log";exit 1; }
 grep -Eq "verification results:: [0-9]+ verified, [1-9][0-9]* errors" "$out/diagnosis.log"
 echo "PASS $family intentional proof failure, no emitted object"
done
