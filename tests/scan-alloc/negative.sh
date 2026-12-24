#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
source "$root/tools/env.sh"
d=$(mktemp -d); trap 'rm -rf "$d"' EXIT
cp "$root/crates/velc-scan/src/"* "$d/"
python3 - "$d/lib.rs" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]); s=p.read_text()
start=s.index('fn alloc_index('); stop=s.index('fn alloc_extend(',start)
f=s[start:stop]
assert f.count('if n<cap')==1
p.write_text(s[:start]+f.replace('if n<cap','if n<=cap')+s[stop:])
PY
if verus --triggers-mode silent --crate-type lib --crate-name velc_scan --edition 2024 --verify-module scanner "$d/standalone.rs" >"$d/proof.log" 2>&1; then
    echo 'ERROR: accepted one-past-end scanf allocation write index' >&2; exit 1
fi
grep -Fq 'postcondition not satisfied' "$d/proof.log"
echo 'PASS scanf allocation: one-past-end write index rejected'
