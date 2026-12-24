#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
cp "$ROOT/crates/velc-stdio/src/"* "$out/"
python3 - "$out/output_bounds.rs" <<'PY'
import pathlib,sys
p=pathlib.Path(sys.argv[1])
s=p.read_text()
old="i+=count;"
if s.count(old)!=1:
    raise SystemExit("missing unique fgets executable cached cursor advance")
p.write_text(s.replace(old,"i+=count+1;"))
PY
if verus --compile --crate-name velc_stdio --edition 2024 --crate-type lib --emit=obj \
    -Cpanic=abort "$out/standalone.rs" -o "$out/rejected.o" >"$out/log" 2>&1; then
    echo 'FAIL Verus accepted fgets consuming its terminator slot' >&2
    exit 1
fi
grep -Fq 'invariant not satisfied' "$out/log"
grep -Fq 'i<=cap-1' "$out/log"
echo 'PASS fgets proof rejects cached advance through the terminator slot'
