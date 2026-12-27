#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
for mode in leading signed;do
 mkdir "$d/$mode"
 python3 - "$mode" "$d/$mode/lib.rs" <<'PY'
from pathlib import Path
import sys
src=Path("crates/velc-integer/src/lib.rs").read_text()
a,b = ("let t=x.trailing_zeros();","let t=x.leading_zeros();") if sys.argv[1]=="leading" else ("rem:from_magnitude(t,n<0)","rem:from_magnitude(t,n>0)")
assert src.count(a)==1
caller=Path("crates/velc-caller/src/lib.rs").resolve()
Path(sys.argv[2]).write_text("#![no_std]\n"+src.replace(a,b).replace("//! Machine-checked","// Machine-checked")+f'\n#[path = "{caller}"]\nmod caller;\n')
PY
 if verus --compile --crate-name velc_integer --crate-type lib --edition 2024 --emit=obj "$d/$mode/lib.rs" -o "$d/$mode.o" >"$d/$mode.log" 2>&1;then echo 'wrong integer operation accepted' >&2;exit 1;fi
 grep -Eq 'error: (assertion failed|postcondition not satisfied|precondition not satisfied|requires not satisfied)' "$d/$mode.log"
 test ! -e "$d/$mode.o"
 if [[ $mode = leading ]];then echo 'PASS integer leading-bit substitution rejected';else echo 'PASS integer wrong signed remainder rejected';fi
done
