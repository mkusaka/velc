#!/usr/bin/env bash
set -euo pipefail
B=$(realpath "${1:?checkout with proof-bearing Floyd applied}")
source "$B/tools/env.sh"
T=$(mktemp -d); trap 'rm -rf -- "$T"' EXIT
python3 - "$B/crates/velc-sort/src/lib.rs" "$T" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]); o=Path(sys.argv[2]); s=p.read_text()
key='compare(s,l,l+1,Tracked(m.borrow()))}<0 {child=l+1;}'
assert s.count(key)==1
(o/'sort.rs').write_text(s.replace(key,key.replace('<0','>0')))
(o/'entry.rs').write_text('#![no_std]\n#[path="%s/velc-caller/src/lib.rs"] mod caller;\n#[path="sort.rs"] mod sort;\n' % p.resolve().parents[2])
PY
cd "$T"
if verus --compile --crate-name sortbench --crate-type lib --emit obj --edition 2021 \
  -Ccodegen-units=1 -Copt-level=3 -Cpanic=abort -Crelocation-model=pic -Ctarget-cpu=x86-64 \
  -Cforce-unwind-tables=no -D warnings entry.rs -o bad.o >bad.log 2>&1; then
  echo 'reversed child selection unexpectedly verified' >&2; exit 1
fi
test ! -e bad.o
grep -q 'assertion failed' bad.log
grep -Fq 'm@.v[child as int]>=' bad.log
printf 'Floyd proof refuses object with wrong largest child\n'
