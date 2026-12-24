#!/usr/bin/env bash
# The wrong service slot stays inside its row; it must still be rejected.
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cp crates/velc-netdb/src/*.rs "$d/"
python3 - "$d/standalone.rs" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]); s=p.read_text()
old=" i*p+j\n}\nfn next_slot"
new=" i*p+(p-1-j)\n}\nfn next_slot"
assert s.count(old)==1 and new not in s
p.write_text(s.replace(old,new))
PY
rc=0
verus --multiple-errors 0 --output-json --compile --emit=obj --crate-name velc_netdb \
    --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic \
    -Ccodegen-units=1 -D warnings --verify-root --verify-function addrinfo_slot \
    -o "$d/wrong.o" "$d/standalone.rs" >"$d/report.json" 2>"$d/diagnostic" || rc=$?
test "$rc" = 1
test ! -e "$d/wrong.o"
python3 - "$d/report.json" "$d/diagnostic" "$d/standalone.rs" <<'PY'
from pathlib import Path
import json, re, sys
report, diagnostics, source=map(Path,sys.argv[1:])
verification=json.loads(report.read_text())["verification-results"]
assert verification["errors"]==1 and not verification.get("success",False) and not verification["encountered-vir-error"]
witness="ensures r as int==i as int*p as int+j as int, r<_n<=96"
lines=[i for i,row in enumerate(source.read_text().splitlines(),1) if row.strip()==witness]
assert len(lines)==1
out=diagnostics.read_text().splitlines()
primary="error: postcondition not satisfied"
error=re.compile(r"(?i)(?<![A-Za-z0-9_])(?:fatal\s+)?error(?:\[[^]]+\])?:")
if [x for x in out if error.search(x)] != [primary,"error: aborting due to 1 previous error"]:
    sys.exit(diagnostics.read_text())
marker=re.compile(r"^\s*(?:-->|:::) "+re.escape(f"{source}:{lines[0]}:")+r"\d+$")
assert sum(bool(marker.fullmatch(x)) for x in out)==1,diagnostics.read_text()
assert any(x.split("|",1)[-1].strip()==witness for x in out if "|" in x),diagnostics.read_text()
PY
echo 'PASS addrinfo slot rejects a different in-row service index (exit 1, no object)'
