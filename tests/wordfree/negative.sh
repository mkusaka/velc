#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
s=$(mktemp -d); trap 'rm -rf -- "$s"' EXIT
cp -r "$ROOT"/crates/velc-{glob,caller,contract,regex} "$s/"
unit=$s/velc-glob/src/standalone.rs
sed 's/Some((cursor, cursor + 1))/Some((cursor + 1, cursor + 1))/'     "$ROOT/crates/velc-glob/src/standalone.rs" >"$unit"
if verus --crate-name velc_glob --crate-type lib --edition 2024 --compile --emit obj -o "$s/must-not-exist.o" "$unit" >"$s/log" 2>&1; then
    echo 'Unexpected proof acceptance of skip-first/out-of-range release'; exit 1
fi
grep -F 'postcondition not satisfied' "$s/log" >/dev/null
test ! -e "$s/must-not-exist.o"
grep -F 'r.unwrap().0 == cursor' "$s/log" >/dev/null
echo 'PASS wordfree executable one-past release mutation rejected'

sed 's/wordfree_release_slot(words, index, first, end)/wordfree_release_slot(words, if index + 1 < end { index + 1 } else { index }, first, end)/' \
    "$ROOT/crates/velc-glob/src/standalone.rs" >"$unit"
if verus --crate-name velc_glob --crate-type lib --edition 2024 --compile --emit obj -o "$s/must-not-exist.o" "$unit" >"$s/log" 2>&1; then
    echo 'Unexpected proof acceptance of in-bounds misordered release'; exit 1
fi
grep -F 'assertion failed' "$s/log" >/dev/null
test ! -e "$s/must-not-exist.o"
grep -F 'issued[i] == first + i' "$s/log" >/dev/null
echo 'PASS wordfree executable bounded but misordered adapter-call mutation rejected'
