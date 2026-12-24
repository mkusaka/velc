#!/usr/bin/env bash
# Verifier-only: do not execute the intentionally incorrect candidate.
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"; source verification/stage_sources.sh
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
src=$(stage_verifier_sources "$t/source" ffi)
python3 - "$t/source/crates/velc-mem/src/extra.rs" <<'PY'
from pathlib import Path
import re,sys
p=Path(sys.argv[1]); s=p.read_text()
a="transfer_prefix(c.dst,c.src,count,Ghost(c.mem@))"
assert s.count(a)==1
s,n=s.replace(a,a.replace(',count,',',count.saturating_sub(1),')),1
assert n==1; p.write_text(s)
PY
if verus --compile --output-json --verify-module memory --crate-name velc --crate-type lib --edition 2021 -Cpanic=abort -Copt-level=3 --emit obj -o "$t/mutated.o" "$src/lib.rs" >"$t/results.json" 2>"$t/error"; then
    echo "one-byte-short memccpy incorrectly verified" >&2; exit 1
fi
test ! -e "$t/mutated.o"
if ! grep -Eq 'postcondition not satisfied' "$t/error" || ! grep -Fq 'velc-mem/src/extra.rs:' "$t/error"; then
    cat "$t/error" >&2; exit 1
fi
python3 - "$t/results.json" <<'PY'
import json,sys
r=json.load(open(sys.argv[1]))['verification-results']
assert r.get('success') is not True and r['errors'] > 0 and not r['encountered-vir-error']
PY
printf '%s\n' 'PASS memccpy one-byte-short prefix mutation violates the real transfer postcondition before object emission'
