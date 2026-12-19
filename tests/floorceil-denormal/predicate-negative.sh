#!/usr/bin/env bash
set -euo pipefail
root=$(realpath "${1:-.}"); cd "$root"; source tools/env.sh
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
python3 - "$d/mutant.rs" <<'PY'
from pathlib import Path
import sys
s=Path("crates/velc-math/src/rounding.rs").read_text()
a=s.index("fn subnormal64(");z=s.index("\n}\n",a)+3
f=s[a:z];key="m>0 && m<0x0010_0000_0000_0000"
assert f.count(key)==1
Path(sys.argv[1]).write_text("#![no_std]\nuse vstd::prelude::*;\nverus! {\n"+f.replace(key,"m<0x0010_0000_0000_0000")+"}\n")
PY
if verus --compile --crate-name floorceil_negative --crate-type lib --edition 2021 --emit obj "$d/mutant.rs" -o "$d/bad.o" >"$d/log" 2>&1;then exit 1;fi
test ! -e "$d/bad.o"
grep -q 'postcondition not satisfied' "$d/log"
echo 'PASS floor/ceil subnormal predicate rejects signed-zero admission without object'
