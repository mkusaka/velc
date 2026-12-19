#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(cd -- "$here/../.." && pwd)
core=$(realpath "${1:?velc artifacts}"); m=$(realpath "${2:?pinned musl}")
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
export VELC_OUT="$core"
cd "$d"
sdk="$root/tools/velc-cc"
bash "$sdk" --velc-dynamic -O2 -Wall -Wextra -Werror -c "$here/boundary.c" -o driver.o
"$m/bin/musl-gcc" -static -no-pie driver.o -o ref
bash "$sdk" -Wl,-Map=native.map driver.o -o native
bash "$sdk" --velc-dynamic driver.o -o pie
test -z "$(nm -u native)"
grep -F 'libvelc.a(stdio.o)' native.map >/dev/null
readelf -lW pie | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
for arm in ref native pie pinpie; do
    if [[ $arm == pinpie ]]; then
        timeout 8 env -i LC_ALL=C "$m/lib/libc.so" ./pie >"$arm.out" 2>"$arm.err"
    else
        timeout 8 env -i LC_ALL=C "./$arm" >"$arm.out" 2>"$arm.err"
    fi
    test ! -s "$arm.err"; test ! -s "$arm.out"
done
echo 'PASS explicit cookie terminal callbacks, tail failure, and no duplicate retry'
