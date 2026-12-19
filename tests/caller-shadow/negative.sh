#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cp -a crates/velc-accounts/src/. "$d/"
sed -i 's/if n == -1 {0} else {-1}/if n == -1 {1} else {-1}/' "$d/caller_shadow.rs"
! cmp -s "$d/caller_shadow.rs" crates/velc-accounts/src/caller_shadow.rs
if verus --compile --crate-name velc_accounts --crate-type lib --edition 2024 --emit obj "$d/standalone.rs" -o "$d/mutant.o" >"$d/log" 2>&1; then exit 1; fi
test ! -e "$d/mutant.o"
grep -Fq 'postcondition not satisfied' "$d/log"; grep -Fq 'caller_shadow.rs' "$d/log"
echo 'PASS live shadow sentinel mutation rejected before object emission'
