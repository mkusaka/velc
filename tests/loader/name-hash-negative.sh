#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
source verification/stage_sources.sh
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
p=$(stage_verifier_sources "$d/input" loader)
python3 - "$p/binding.rs" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text()
old='let mut hash=0u32;'
assert s.count(old)==1
p.write_text(s.replace(old,'let mut hash=1u32;',1))
PY
if verus --crate-name velc_loader --crate-type lib --edition 2024 -Cpanic=abort \
  --verify-only-module binding --verify-function name_at --compile --emit obj \
  -o "$d/mutant.o" "$p/standalone.rs" >"$d/verus.log" 2>&1;then exit 1;fi
grep -Fq 'invariant not satisfied before loop' "$d/verus.log"
grep -Fq 'hash==elf_name_hash(start.lo,at)' "$d/verus.log"
test ! -e "$d/mutant.o"
echo 'PASS actual name-at hash seed mutant rejected in the prefix invariant, no emitted object'
