#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
source verification/stage_sources.sh
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
work=$(stage_verifier_sources "$t/case" posix)
sed -i 's/Stat {pad:0,reserved:\[0;3\],\.\.s}/Stat {pad:0,reserved:[0;3],ino:0,..s}/' "$work/posix.rs"
! cmp -s "$work/posix.rs" crates/velc-posix/src/posix.rs
if verus --compile --crate-name velc_posix --crate-type lib --edition 2024 -Cpanic=abort --emit obj "$work/standalone.rs" -o "$t/bad.o" >"$t/log" 2>&1; then exit 1; fi
test ! -e "$t/bad.o"; grep -q 'postcondition not satisfied' "$t/log"; grep -q 'r.ino==s.ino' "$t/log"
echo 'PASS stat normalization rejects cleared semantic inode before object emission'
