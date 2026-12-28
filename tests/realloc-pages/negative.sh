#!/bin/bash
set -eu;source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -a crates/velc-{alloc,contract} "$d/";s=$d/velc-alloc/src
sed -i 's/let sum=size+4127;/let sum=size+4126;/' "$s/resize_tx.rs"
! cmp -s crates/velc-alloc/src/resize_tx.rs "$s/resize_tx.rs" || exit 1
if verus --compile --crate-name velc_alloc --crate-type lib --edition 2024 -Cpanic=abort --emit obj -o "$d/bad.o" "$s/lib.rs" >"$d/log" 2>&1;then exit 1;fi
test ! -e "$d/bad.o";grep -q 'postcondition not satisfied' "$d/log";echo 'PASS page growth rounding mutation: rejected before object emission'
