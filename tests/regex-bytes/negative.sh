#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
if [[ -n ${VELC_ENV:-} ]]; then source "$VELC_ENV"; else source "$root/tools/env.sh"; fi
cd "$root"
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
# The unit also uses the character translation of velc-mb.
mkdir -p "$t/velc-regex" "$t/velc-mb"
cp -a crates/velc-regex/src "$t/velc-regex/"
cp -a crates/velc-mb/src "$t/velc-mb/"
bounds=$t/velc-regex/src/bounds.rs
compile() {
    verus --output-json --compile --crate-name velc_regex --crate-type lib --edition 2024 \
        -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings \
        "$t/velc-regex/src/standalone.rs" -o "$t/$1.o" >"$t/$1.json" 2>"$t/$1.errors"
}
compile original || { cat "$t/original.errors" >&2; exit 1; }
test -s "$t/original.o"
for target in range gap advance; do
    python3 - "$target" crates/velc-regex/src/bounds.rs "$bounds" <<'PY'
import sys
from pathlib import Path
old, new = {"range": ("a <= x && x <= b\n", "a <= x && x < b\n"),
            "gap": ("(Some((next, min - 1)), max + 1)", "(Some((next, min)), max + 1)"),
            "advance": ("Some(p + w as usize)", "Some(p + 1)")}[sys.argv[1]]
text = Path(sys.argv[2]).read_text()
assert text.count(old) == 1
Path(sys.argv[3]).write_text(text.replace(old, new))
PY
    if compile "$target"; then
        echo "unexpected verifier success: $target" >&2; exit 1
    fi
    test ! -e "$t/$target.o"
    grep -Fq 'postcondition not satisfied' "$t/$target.errors" || { cat "$t/$target.errors" >&2; exit 1; }
done
echo 'PASS corrupted range, gap and byte advance arithmetic refused before object emission'
