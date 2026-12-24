#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd);source "$here/../../tools/env.sh";cd "$ROOT";source verification/stage_sources.sh
t=$(mktemp -d);trap 'rm -rf -- "$t"' EXIT
src=$(stage_verifier_sources "$t/trial" ffi)
p="$t/trial/crates/velc-mem/src/compare.rs"
python3 - "$p" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text();old='let t=bits.trailing_zeros();';assert s.count(old)==1;p.write_text(s.replace(old,'let t=bits.leading_zeros();'))
PY
if verus --output-json --compile --verify-module memory::compare --crate-name velc --crate-type lib --edition 2021 -Cpanic=abort -Copt-level=3 --emit obj -o "$t/wrong.o" "$src/lib.rs" >"$t/v.json" 2>"$t/v.log";then exit 1;fi
test ! -e "$t/wrong.o";grep -F 'velc-mem/src/compare.rs:' "$t/v.log" >/dev/null;grep -Eq 'assertion failed|postcondition not satisfied' "$t/v.log"
python3 - "$t/v.json" <<'PY'
import json,sys
d=json.load(open(sys.argv[1]))['verification-results'];assert d.get('success') is not True and d.get('errors',0)>0 and d['encountered-vir-error'] is False, d
PY
echo 'PASS reverse mismatch-lane priority rejected by checked scan before object emission'
