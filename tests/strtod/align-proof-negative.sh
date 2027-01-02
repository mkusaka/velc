#!/usr/bin/env bash
set -euo pipefail
source tools/env.sh
D=$(mktemp -d)
trap 'rm -rf "$D"' EXIT
cp -R crates/velc-strtod/src/. "$D/"
opts=(--crate-name velc_strtod --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3
    -Crelocation-model=pic -Ccodegen-units=1 -Cmetadata=velc -Dwarnings "$D/standalone.rs")
verus "${opts[@]}" >"$D/right" 2>&1 || { head -n 80 "$D/right"; exit 1; }
python3 - "$D/ring_words.rs" <<'PYEOF'
from pathlib import Path
import sys
p=Path(sys.argv[1]); s=p.read_text()
assert s.count('s.point += 9-rem;')==1
p.write_text(s.replace('s.point += 9-rem;', 's.point += 8-rem;'))
PYEOF
if verus "${opts[@]}" --compile --emit=obj -o "$D/wrong.o" >"$D/wrong" 2>&1; then
    printf '%s\n' 'Wrong alignment increment unexpectedly verified' >&2
    exit 1
fi
[[ ! -e $D/wrong.o ]]
if ! grep -E '^error: (assertion failed|postcondition not satisfied)' "$D/wrong" ||
    ! grep -E 'assert\(e.*old_exp|r.point % 9 == 0|decimal_magnitude\(value\(words@, s.head' "$D/wrong"; then
    head -n 80 "$D/wrong"
    exit 1
fi
printf '%s\n' 'PASS alignment proof: wrong decimal increment rejected in align without emitting an object'
