#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp crates/velc-posix/src/{checks,posix,standalone}.rs "$d/"
sed -i 's/^    adev == bdev \&\& aino == bino$/    adev == bdev || aino == bino/' "$d/checks.rs"
! cmp -s crates/velc-posix/src/checks.rs "$d/checks.rs"
if verus --compile --crate-name velc_posix --crate-type lib --edition 2024 -C panic=abort -C opt-level=3 -C relocation-model=pic -C codegen-units=1 --emit obj -o "$d/mutant.o" "$d/standalone.rs" > "$d/log" 2>&1;then exit 1;fi
[[ ! -e "$d/mutant.o" ]];grep -q 'postcondition not satisfied' "$d/log"
echo 'PASS get_current_dir_name: flawed same-device-only approval rejected'
