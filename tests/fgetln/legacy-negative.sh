#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(cd -- "$here/../.." && pwd)
source "$root/tools/env.sh"
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
cp "$root/crates/velc-stdio/src/"* "$out/"
python3 - "$out/stdio_ext.rs" <<'PY'
import pathlib
import sys
p = pathlib.Path(sys.argv[1])
s = p.read_text()
old = "{ i<room && room-i>1 }"
if s.count(old) != 1:
    raise SystemExit("missing unique executable admission check")
p.write_text(s.replace(old, "{ i<room }"))
PY
if verus --compile --cfg velc_getdelim_musl126 --crate-name velc_stdio --edition 2024 \
     --crate-type lib --emit=obj -Cpanic=abort "$out/standalone.rs" -o "$out/rejected.o" >"$out/log" 2>&1; then
    echo 'FAIL Verus accepted optional getdelim without required spare byte' >&2
    exit 1
fi
grep -Fq 'error: postcondition not satisfied' "$out/log"
grep -Fq 'i as int+1<room' "$out/log"
echo 'PASS optional Verus getdelim route rejects admission without spare terminator byte'
