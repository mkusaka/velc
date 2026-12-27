#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
source "$ROOT/verification/stage_sources.sh"
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
s=$(stage_verifier_sources "$t/tree" makeshim)
sed -i 's/47,100,101,118,47,116,116,121,0/47,100,101,118,47,116,116,121,1/' "$s/standalone.rs"
if verus --output-json --compile --crate-name velc_makeshim --crate-type lib --edition 2024 \
   -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings \
   "$s/standalone.rs" -o "$t/mutant.o" >"$t/result.json" 2>"$t/errors"; then
    echo 'unexpected verification of nonterminated ctermid bytes' >&2; exit 1
fi
test ! -e "$t/mutant.o"
grep -F 'postcondition not satisfied' "$t/errors" >/dev/null
echo 'PASS changed ctermid NUL refused before object emission'
