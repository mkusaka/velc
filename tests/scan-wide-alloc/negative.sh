#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
source "$root/tools/env.sh"
d=$(mktemp -d); trap 'rm -rf "$d"' EXIT
cp "$root/crates/velc-scan/src/"* "$d/"
python3 - "$d/wide_bytes.rs" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]); s=p.read_text()
start=s.index("fn wide_heap_extent("); stop=s.index("struct Pending",start)
f=s[start:stop]
assert f.count('Some(n*4)')==1
p.write_text(s[:start]+f.replace('Some(n*4)','Some(n*2)')+s[stop:])
PY
if verus --triggers-mode silent --crate-type lib --crate-name velc_scan --edition 2024 --verify-module scanner::wide_bytes "$d/standalone.rs" >"$d/proof.log" 2>&1; then
    echo 'ERROR: accepted under-sized wchar allocation' >&2; exit 1
fi
grep -Fq 'postcondition not satisfied' "$d/proof.log"
echo 'PASS scanf allocation: under-sized wchar extent rejected'
