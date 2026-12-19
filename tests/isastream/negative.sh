#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cp -a crates/velc-linux/src/. "$d/"
sed -i 's/if status < 0 { -1 } else { 0 }/if status <= 0 { -1 } else { 0 }/' "$d/locks.rs"
! cmp -s crates/velc-linux/src/locks.rs "$d/locks.rs"
if verus --compile --crate-type lib --crate-name velc_linux --edition 2024 -Cpanic=abort --emit obj "$d/standalone.rs" -o "$d/mutant.o" > "$d/log" 2>&1; then
    echo 'a zero F_GETFD result must not be reported as a failed query' >&2; exit 1
fi
test ! -e "$d/mutant.o"
grep -Fq 'postcondition not satisfied' "$d/log"
grep -Fq 'locks.rs' "$d/log"
echo 'PASS isastream: incorrect zero-status classifier rejected before object emission'
