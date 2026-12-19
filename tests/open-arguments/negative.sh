#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";source verification/stage_sources.sh
t=$(mktemp -d);trap 'rm -rf -- "$t"' EXIT
src=$(stage_verifier_sources "$t/source" rt)
python3 - "$src/startup_checks.rs" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text()
a='nr:257,a:fd_word,b:path,c:(flags | 0o100000) as usize,d:mode as usize'
b='nr:257,a:fd_word,b:path,c:(flags | 0o100000) as usize,d:0'
assert s.count(a)==1;p.write_text(s.replace(a,b))
PY
if verus --compile --output-json --crate-name velc_runtime --crate-type lib --edition 2024 --emit obj -Cpanic=abort -Copt-level=3 "$src/standalone.rs" -o "$t/bad.o" >"$t/results" 2>"$t/err";then exit 1;fi
test ! -e "$t/bad.o"
grep -Fq 'postcondition not satisfied' "$t/err"
grep -Fq 'startup_checks.rs' "$t/err"
echo 'PASS live openat mode-dispatch mutation rejected before object emission'
