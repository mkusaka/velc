#!/usr/bin/env bash
set -euo pipefail;source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
mkdir "$d/crates";cp -R crates/velc-{ffi,mem,string,ctype,sort,integer,path,math,fnmatch} "$d/crates/"
python3 - "$d/crates/velc-mem/src/raw.rs" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text();s1='let r=!((lo as u64)|((hi as u64)<<32));';assert s.count(s1)==1;p.write_text(s.replace(s1,'let r=!((hi as u64)|((lo as u64)<<32));'))
PY
if verus --compile --crate-name velc --crate-type lib --edition 2021 --emit obj -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 -Ctarget-cpu=x86-64 -Cforce-unwind-tables=no "$d/crates/velc-ffi/src/lib.rs" -o "$d/out.o" >"$d/log" 2>&1;then exit 1;fi
test ! -e "$d/out.o";grep -q 'raw.rs' "$d/log";grep -Eq 'requires not satisfied|precondition not satisfied|postcondition not satisfied|assertion failed' "$d/log"
echo 'PASS memcmp AVX2 equality-half swap rejected pre-object'
