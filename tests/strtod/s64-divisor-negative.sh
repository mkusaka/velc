#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-strtod/src/. "$d/"
opts=(--crate-name velc_strtod --crate-type lib --edition 2024
    --verify-only-module limbs::words --verify-function div_pass "$d/standalone.rs")
verus "${opts[@]}" >"$d/clean.log" 2>&1 || { cat "$d/clean.log" >&2; exit 1; }
python3 - "$d/ring_words.rs" <<'PY'
from pathlib import Path
import sys
p = Path(sys.argv[1]); source = p.read_text()
before, division = source.split('\nfn div_pass(', 1)
store = 'store(words, head, k, next.0);'
assert division.count(store) == 1
p.write_text(before + '\nfn div_pass(' + division.replace(
    store, 'store(words, head, k, if shift == 9 { next.0 >> 1 } else { next.0 });'))
PY
if verus "${opts[@]}" --compile --emit=obj -o "$d/wrong.o" >"$d/wrong.log" 2>&1; then
    echo 'wrong grouped ring divisor passed verification' >&2; exit 1
fi
if [[ -e "$d/wrong.o" ]] || ! grep -q 'assertion failed' "$d/wrong.log" ||
    ! grep -Fq 'if j==i { assert(word(words@,h,i)==next.0); }' "$d/wrong.log"; then
    cat "$d/wrong.log" >&2; exit 1
fi
echo 'PASS live binary80 ring divisor: extra halving rejected at stored quotient assertion'
