#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cp "$ROOT"/crates/velc-loader/src/*.rs "$d/"
sed -i 's/{usize::MAX-(distance-offset)+1}/{usize::MAX-(distance-offset)}/' "$d/relocs.rs"
if cmp -s "$ROOT/crates/velc-loader/src/relocs.rs" "$d/relocs.rs"; then
 echo 'stale main initial-exec displacement mutation' >&2; exit 1
fi
if verus --crate-type lib --crate-name velc_loader --edition 2024 --compile --emit obj -Cpanic=abort -o "$d/bad.o" "$d/standalone.rs" >"$d/reject.log" 2>&1; then
 echo 'bad TLS displacement verified' >&2; exit 1
fi
[[ ! -e "$d/bad.o" ]]
grep -q 'postcondition not satisfied' "$d/reject.log"
grep -q 'r as int+distance as int==offset as int+usize::MAX as int+1' "$d/reject.log"
echo "PASS executable IE TLS displacement mutation rejected before object emission"
