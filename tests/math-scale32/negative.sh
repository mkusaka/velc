#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"
source tools/env.sh
t=$(mktemp -d)
trap 'rm -rf -- "$t"' EXIT
cp crates/velc-bytes/src/scale.rs "$t/"
printf '#![no_std]\npub mod scale;\n' >"$t/standalone.rs"
# One extra fraction bit makes the factor no longer a power of two.
python3 - "$t/scale.rs" <<'PY'
from pathlib import Path
import re
import sys
p = Path(sys.argv[1])
s = p.read_text()
i = s.index("fn scale32_word")
a, b = s[:i], s[i:]
b, n = re.subn(r"let r\s*=\s*e\s*<<\s*23\s*;", "let r=(e<<23)|1;", b, count=1)
assert n == 1
p.write_text(a + b)
PY
if verus --compile --crate-name velc_scale --crate-type lib --edition 2024 \
    -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 \
    --emit obj -o "$t/mutant.o" "$t/standalone.rs" >"$t/report" 2>&1; then
    exit 1
fi
test ! -e "$t/mutant.o"
grep -Eq 'requires not satisfied|postcondition not satisfied|assertion failed' "$t/report"
echo 'PASS scale32 intentional proof failure, no emitted object'
