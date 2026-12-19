#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
source verification/stage_sources.sh
src=$(stage_verifier_sources "$d/closure" thread_meta)
sed -i 's/{(203,n)}/{(203,n as u32 as usize)}/' "$src/standalone.rs"
! cmp -s "$src/standalone.rs" crates/velc-thread_meta/src/standalone.rs
if verus --compile --crate-name velc_thread_meta --crate-type lib --edition 2024 --emit obj "$src/standalone.rs" -o "$d/mutant.o" >"$d/log" 2>&1;then exit 1;fi
test ! -e "$d/mutant.o"; grep -Fq 'postcondition not satisfied' "$d/log"
echo 'PASS full-width sched_setaffinity proof mutation rejected before object'
