#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
source verification/stage_sources.sh
src=$(stage_verifier_sources "$d/closure" thread_meta)
python3 - "$src/standalone.rs" <<'PY_MUTATION'
from pathlib import Path
import sys
f=Path(sys.argv[1]); text=f.read_text()
old='None=>(142,'; new='None=>(144,'
assert text.count(old)==1
f.write_text(text.replace(old,new))
PY_MUTATION
! cmp -s "$src/standalone.rs" crates/velc-thread_meta/src/standalone.rs
if verus --compile --crate-name velc_thread_meta --crate-type lib --edition 2024 --emit obj "$src/standalone.rs" -o "$d/mutant.o" >"$d/log" 2>&1;then exit 1;fi
test ! -e "$d/mutant.o"; grep -Fq 'postcondition not satisfied' "$d/log"
echo 'PASS pthread scheduler selector mutation rejected before object'
