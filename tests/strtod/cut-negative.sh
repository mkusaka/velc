#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-strtod/src/. "$d/"
python3 - "$d/lib.rs" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text()
a='assert(below_word(d@,whole as int)) by {let j=i as int;};\n            return (odd,true);'
b=a.replace('return (odd,true);','return (odd,false);')
assert s.count(a)==1
p.write_text(s.replace(a,b))
PY
if verus --verify-only-module float_parse --verify-function cut_words --crate-name velc_strtod --crate-type lib --edition 2024 "$d/standalone.rs" >"$d/proof.log" 2>&1;then
    echo 'Cross-word sticky omission verified!' >&2;exit 1
fi
grep -Fq 'postcondition not satisfied' "$d/proof.log" || { cat "$d/proof.log" >&2;exit 1; }
echo 'Float mantissa cut proof rejects omission of a nonzero lower word'
