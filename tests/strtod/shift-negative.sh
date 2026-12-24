#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-strtod/src/. "$d/"
python3 - "$d/lib.rs" <<'PY_MUTATE'
import pathlib
import sys

p = pathlib.Path(sys.argv[1])
source = p.read_text()
anchor = "let emitted=lo|carry;"
assert source.count(anchor) == 1, "shift_words runtime carry anchor changed"
p.write_text(source.replace(anchor, "let emitted=lo;", 1))
PY_MUTATE
if verus --verify-only-module float_parse --verify-function shift_words --crate-name velc_strtod --crate-type lib --edition 2024 "$d/standalone.rs" >"$d/proof.log" 2>&1;then
    echo 'Ignored previous limb carry passed whole-array alignment proof' >&2;exit 1
fi
grep -Eq 'invariant not satisfied|assertion failed|postcondition not satisfied' "$d/proof.log" || { cat "$d/proof.log" >&2;exit 1; }
echo 'Whole Big alignment proof rejects dropping the previous limb carry'
