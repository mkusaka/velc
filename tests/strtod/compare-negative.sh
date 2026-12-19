#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-strtod/src/. "$d/"
python3 - "$d/lib.rs" <<'PY'
from pathlib import Path
import sys
p = Path(sys.argv[1])
source = p.read_text()
start = source.index("fn compare_words")
end = source.index("#[derive(Clone)]", start)
fn = source[start:end]
assert fn.count("        n=j;") == 1
p.write_text(source[:start] + fn.replace("        n=j;", "        return 0;") + source[end:])
PY
if verus --verify-only-module float_parse --verify-function compare_words --crate-name velc_strtod --crate-type lib --edition 2024 "$d/standalone.rs" >"$d/proof.log" 2>&1;then
    echo 'False equality after matching the high limb passed comparison proof' >&2;exit 1
fi
grep -Fq 'postcondition not satisfied' "$d/proof.log" || { cat "$d/proof.log" >&2;exit 1; }
echo 'Whole Big comparison proof rejects declaring equality before reading lower limbs'
