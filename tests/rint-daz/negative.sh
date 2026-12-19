#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd); cd "$root"
source tools/env.sh
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
python3 - "$d/mutant.rs" <<'PY'
from pathlib import Path
import sys
text=Path("crates/velc-math/src/rounding.rs").read_text()
start=text.index("fn rint_operand(")
end=text.index("\n}\n",start)+3
body=text[start:end]
src="if control&64!=0 && magnitude"
assert body.count(src)==1
Path(sys.argv[1]).write_text("#![no_std]\nuse vstd::prelude::*;\nverus! {\n"+body.replace(src,"if control&32!=0 && magnitude")+"}\n")
PY
if verus --compile --crate-name rint_negative --crate-type lib --emit obj --edition 2021 -Cpanic=abort "$d/mutant.rs" -o "$d/bad.o" >"$d/log" 2>&1;then exit 2;fi
test ! -e "$d/bad.o";grep -q 'postcondition not satisfied' "$d/log"
echo 'PASS rint DAZ control-bit mutation rejected, no emitted object'
