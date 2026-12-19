#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
python3 - crates/velc-memadvice/src/standalone.rs "$d/standalone.rs" <<'PY'
from pathlib import Path
import sys
p, dest = map(Path, sys.argv[1:])
s = p.read_text()
old, bad = 'Op::RemapFile=>216}}', 'Op::RemapFile=>217}}'
assert s.count(old) == 1
dest.write_text(s.replace(old, bad))
PY
if verus --compile --crate-name velc_memadvice --crate-type lib --edition 2024 --emit obj -o "$d/bad.o" "$d/standalone.rs" >"$d/log" 2>&1; then
  echo 'mutated syscall route verified unexpectedly' >&2
  exit 1
fi
test ! -e "$d/bad.o"
grep -Fq 'postcondition not satisfied' "$d/log"
echo 'PASS remap_file_pages syscall-route mutation rejected before object'
