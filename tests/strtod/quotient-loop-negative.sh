#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-strtod/src/. "$d/"
python3 - "$d/lib.rs" <<'PY'
from pathlib import Path
import sys
p = Path(sys.argv[1])
s = p.read_text()
a = s.index("fn quotient_loop")
b = s.index("#[derive(Clone)]", a)
body = s[a:b]
assert body.count("while count>0") == 1
p.write_text(s[:a] + body.replace("while count>0", "while count>1") + s[b:])
PY
if verus --verify-only-module float_parse --verify-function quotient_loop --crate-name velc_strtod --crate-type lib --edition 2024 "$d/standalone.rs" >"$d/proof.log" 2>&1;then
    echo 'Skipping the low quotient bit passed the whole-loop proof' >&2;exit 1
fi
grep -Eq 'assertion failed|postcondition not satisfied|precondition not satisfied' "$d/proof.log" || { cat "$d/proof.log" >&2;exit 1; }
echo 'Whole quotient proof rejects stopping before the least significant bit'
