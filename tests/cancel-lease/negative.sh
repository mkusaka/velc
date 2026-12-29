#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
for case in stale_ticket child_gate wrap_counter; do
    dir="$t/$case"
    mkdir "$dir"
    cp crates/velc-thread_unit/src/* "$dir/"
    python3 - "$case" "$dir/cancel_lease.rs" <<'PY'
from pathlib import Path
import sys
case, name = sys.argv[1:]
p = Path(name)
s = p.read_text()
needles = {
  'stale_ticket': ('key != 0 && entry.ticket == key && entry.worker != 0 }\n           else', 'key != 0 && entry.ticket != key && entry.worker != 0 }\n           else'),
  'child_gate': ('    child == 0\n}', '    child <= 1\n}'),
  'wrap_counter': ('Some((next, next + 1))', 'Some((next, next))'),
}
a, b = needles[case]
assert s.count(a) == 1
p.write_text(s.replace(a, b, 1))
PY
    if verus --output-json --compile --crate-name velc_thread_unit --crate-type lib --edition 2024 \
        -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings \
        "$dir/standalone.rs" -o "$dir/bad.o" >"$dir/result.json" 2>"$dir/errors"; then
        echo "unexpected verifier success: $case" >&2; exit 1
    fi
    test ! -e "$dir/bad.o"
    grep -F 'postcondition not satisfied' "$dir/errors" >/dev/null
    printf 'PASS %s: wrong executable postcondition rejected without object\n' "$case"
done
