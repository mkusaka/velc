#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(cd -- "$here/../.." && pwd)
source "$root/tools/env.sh"
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
cp "$root/crates/velc-stdio/src/"* "$out/"
python3 - "$out/lines_math.rs" <<'PY'
import pathlib, sys
p = pathlib.Path(sys.argv[1])
src = p.read_text()
old, new = "let budget=room-i-1;", "let budget=room-i;"
if src.count(old) != 1:
    raise SystemExit("missing unique executable line_window terminator budget")
p.write_text(src.replace(old, new))
PY
if verus --compile --crate-name velc_stdio --edition 2024 --crate-type lib --emit=obj \
    -Cpanic=abort "$out/standalone.rs" -o "$out/rejected.o" >"$out/reject.log" 2>&1; then
    echo 'FAIL Verus accepted loss of getline terminator room' >&2
    exit 1
fi
grep -Fq 'error: postcondition not satisfied' "$out/reject.log"
grep -Fq 'i as int+r<room<=isize::MAX' "$out/reject.log"
echo 'PASS Verus rejects missing getline terminator room (actual line_window production budget)'
