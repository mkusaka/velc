#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cp -a crates/velc-{arch,caller,contract,dirfd,lock,regex} "$d/"
p=$d/velc-dirfd/src
sed -i 's/^    if increment == 0 { Some(0) } else { None }/    if increment == 0 { Some(1) } else { None }/' "$p/io.rs"
! cmp -s "$p/io.rs" crates/velc-dirfd/src/io.rs
if verus --compile --crate-name velc_dirfd --crate-type lib --edition 2024 --emit obj "$p/standalone.rs" -o "$d/mutant.o" >"$d/log" 2>&1; then exit 1; fi
test ! -e "$d/mutant.o"
grep -Fq 'postcondition not satisfied' "$d/log"; grep -Fq 'io.rs' "$d/log"
echo 'PASS sbrk zero-only syscall argument mutation rejected before object'
