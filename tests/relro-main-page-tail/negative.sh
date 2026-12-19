#!/usr/bin/env bash
# A normal main image with a same-page GNU tail used to be rejected.
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
source verification/stage_sources.sh
stage_verifier_sources "$d/copy" loader > /dev/null
p="$d/copy/crates/velc-loader/src/layout.rs"
python3 - "$p" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text();k="if !(app||plugin) || requested.hi-data.hi>=PAGE"
assert s.count(k)==1
p.write_text(s.replace(k,"if !plugin || requested.hi-data.hi>=PAGE"))
PY
if verus --compile --crate-name velc_loader --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 --emit obj "$d/copy/crates/velc-loader/src/standalone.rs" -o "$d/wrong.o" >"$d/log" 2>&1;then exit 1;fi
test ! -e "$d/wrong.o"
grep -Fq 'postcondition not satisfied' "$d/log"
grep -Fq 'r.is_some() <==>' "$d/log"
echo 'PASS main GNU RELRO page-tail completeness: denying a normal main object rejected before object emission'
