#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
python3 - "$d/base.rs" <<'PY'
import sys
from pathlib import Path
s=Path('crates/velc-math/src/rounding.rs').read_text()
a=s.index('// rem is the dropped magnitude');b=s.index('// Exponent/prefix encoding',a)
Path(sys.argv[1]).write_text('#![no_std]\nuse vstd::prelude::*;\nverus! {\n'+s[a:b]+'}\n')
PY
for arm in proper other;do
 if [[ $arm = proper ]];then cp "$d/base.rs" "$d/rounding.rs"
 else
  sed 's/cell_distance(other,unit,rem)/cell_distance(other,unit,0)/' "$d/base.rs" >"$d/rounding.rs"
  ! cmp -s "$d/rounding.rs" "$d/base.rs"
 fi
 if verus --no-cheating --compile --crate-type lib --edition 2024 --crate-name rounding_cell --emit obj -o "$d/$arm.o" "$d/rounding.rs" >"$d/$arm.log" 2>&1;then
  [[ $arm = proper ]]
 else
  [[ $arm = other ]];grep -Eq 'postcondition not satisfied|assertion failed' "$d/$arm.log";test ! -e "$d/$arm.o"
 fi
done
echo 'PASS nearest-cell proof denies comparing other candidate distances to the wrong input'
