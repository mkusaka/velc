#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -a crates/velc-memadvice/src/. "$d/"
sed -i 's/Op::LockAll=>151,/Op::LockAll=>152,/' "$d/standalone.rs"
! cmp -s "$d/standalone.rs" crates/velc-memadvice/src/standalone.rs
if verus --compile --crate-name velc_memadvice --crate-type lib --edition 2024 --emit obj "$d/standalone.rs" -o "$d/mutant.o" >"$d/log" 2>&1;then exit 1;fi
test ! -e "$d/mutant.o"; grep -F 'postcondition not satisfied' "$d/log"
