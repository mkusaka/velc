#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
s=$(mktemp -d); trap 'rm -rf -- "$s"' EXIT
cp -r "$ROOT/crates/velc-stdio/src" "$s/"
sed -i 's/^    pending != 0 \&\& drained$/    pending != 0 || drained/' "$s/src/cookie.rs"
! cmp -s "$ROOT/crates/velc-stdio/src/cookie.rs" "$s/src/cookie.rs"
if verus --crate-name velc_stdio --crate-type lib --edition 2024 --compile --emit obj -o "$s/tail-mutant.o" "$s/src/standalone.rs" >"$s/log" 2>&1; then
    echo 'Unexpected proof acceptance of tail dispatch with empty/short payload'; exit 1
fi
grep -F 'postcondition not satisfied' "$s/log" >/dev/null
grep -F 'pending != 0 && drained' "$s/log" >/dev/null
test ! -e "$s/tail-mutant.o"
echo 'PASS terminal cookie executable dispatch mutation rejected'
