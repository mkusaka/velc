#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"
source tools/env.sh
t=$(mktemp -d)
trap 'rm -rf -- "$t"' EXIT
mkdir "$t/crates"
cp -R crates/velc-{ffi,mem,string,ctype,sort,integer,path,math,fnmatch} "$t/crates/"
python3 - "$t/crates/velc-sort/src/lib.rs" <<'PY'
import re
import sys
from pathlib import Path
p = Path(sys.argv[1])
s = p.read_text()
i = s.index("unsafe fn find(")
end = s.index("\n#[inline]", i)
mid = re.compile(r"let m\s*=\s*lo\s*\+\s*\(hi\s*-\s*lo\)\s*/\s*2\s*;")
f = s[i:end]
assert "bsearch_half(" in f
assert len(mid.findall(f)) == 1
p.write_text(s[:i] + mid.sub("let m=lo;", f) + s[end:])
PY
if verus --verify-module sort --crate-name velc --crate-type lib --edition 2021 \
    --emit=obj --compile -Cpanic=abort -o "$t/mutant.o" \
    "$t/crates/velc-ffi/src/lib.rs" >"$t/report" 2>&1; then
    echo 'midpoint mutation unexpectedly accepted' >&2
    exit 1
fi
test ! -e "$t/mutant.o"
grep -Fq 'error: precondition not satisfied' "$t/report"
grep -Fq 'bsearch_half(width,' "$t/report"
echo 'PASS bsearch halving intentional proof failure, no emitted object'
