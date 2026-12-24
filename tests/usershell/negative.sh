#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(cd -- "$here/../.." && pwd)
source "$root/tools/env.sh"
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
source "$root/verification/stage_sources.sh"
src=$(stage_verifier_sources "$out/closure" accounts)
python3 - "$root/crates/velc-accounts/src/standalone.rs" "$src/standalone.rs" <<'PY'
import pathlib
import sys
s=pathlib.Path(sys.argv[1]).read_text()
old="if got<=0 || got as usize>=capacity"
if s.count(old) != 1:
    raise SystemExit("missing unique actual shell-line extent guard")
pathlib.Path(sys.argv[2]).write_text(s.replace(old, "if got<=0 || got as usize>capacity"))
PY
if verus --compile --crate-name velc_accounts --edition 2024 --crate-type lib --emit=obj \
    -Cpanic=abort "$src/standalone.rs" -o "$out/rejected.o" >"$out/log" 2>&1; then
    echo 'FAIL Verus accepted shell output without a getline terminator byte' >&2
    exit 1
fi
test ! -e "$out/rejected.o"
grep -Fq 'error: postcondition not satisfied' "$out/log"
grep -Fq '0<got<capacity' "$out/log"
echo 'PASS Verus rejects a shell line leaving no room for its getline terminator'
