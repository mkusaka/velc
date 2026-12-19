#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
source "$ROOT/verification/stage_sources.sh"
work=$(stage_verifier_sources "$d/exit-registry" rt)
python3 - "$work/exit_plan.rs" <<'PY'
import sys
from pathlib import Path
p=Path(sys.argv[1]);s=p.read_text();a='if n<32 {Some(n)}';assert s.count(a)==1;p.write_text(s.replace(a,'if n<=32 {Some(n)}'))
PY
if verus --compile --crate-name velc_runtime --crate-type lib --edition 2024 -Cpanic=abort --emit obj -o "$d/runtime.o" "$work/standalone.rs" >"$d/log" 2>&1;then exit 1;fi
test ! -e "$d/runtime.o";grep -q 'postcondition not satisfied' "$d/log"
echo 'PASS exit registry proof mutation: accepting callback 33 rejected before object'
