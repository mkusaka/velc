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
a = s.index("fn align_quotient")
b = s.index("fn halve_word", a)
part = s[a:b]
needle = "    shift_words(src,used,dst,s)"
assert part.count(needle) == 1
p.write_text(s[:a] + part.replace(needle, "    shift_words(src,used,dst,if s>0 {s-1}else{s})") + s[b:])
PY
if verus --verify-only-module float_parse --verify-function align_quotient --crate-name velc_strtod --crate-type lib --edition 2024 "$d/standalone.rs" >"$d/proof.log" 2>&1;then
    echo 'One-bit divisor under-alignment passed the live value proof' >&2;exit 1
fi
grep -Fq 'postcondition not satisfied' "$d/proof.log" || { cat "$d/proof.log" >&2;exit 1; }
echo 'Quotient alignment proof rejects shifting one bit short'
