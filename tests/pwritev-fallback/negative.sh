#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cp -a crates/velc-vector/src/. "$d/"
sed -i 's/if fl \& mask != 0/if fl \& mask != 0 \&\& fl != -1/' "$d/checks.rs"
! cmp -s crates/velc-vector/src/checks.rs "$d/checks.rs"
if verus --compile --crate-type lib --crate-name velc_vector --edition 2024 -Cpanic=abort --emit obj "$d/standalone.rs" -o "$d/mutant.o" > "$d/log" 2>&1; then
    echo 'invalid F_GETFL sentinel bypassed the fallback proof' >&2; exit 1
fi
test ! -e "$d/mutant.o"
grep -Fq 'postcondition not satisfied' "$d/log"
grep -Fq 'checks.rs' "$d/log"
echo 'PASS native pwritev F_GETFL error sentinel mutation denied before object'
