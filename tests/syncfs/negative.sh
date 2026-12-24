#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -a crates/velc-fsmeta/src/. "$d/"
sed -i 's/Writeback::Filesystem=>306}/Writeback::Filesystem=>162}/' "$d/checks.rs"
! cmp -s "$d/checks.rs" crates/velc-fsmeta/src/checks.rs
if verus --compile --crate-name velc_fsmeta --crate-type lib --edition 2024 --emit obj "$d/standalone.rs" -o "$d/mutant.o" >"$d/log" 2>&1;then exit 1;fi
test ! -e "$d/mutant.o"; grep -Fq 'postcondition not satisfied' "$d/log"
grep -Fq 'checks.rs' "$d/log"
echo 'PASS live syncfs-only syscall selector mutation rejected before object emission'
