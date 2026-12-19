#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}");M="$MUSL_PREFIX/lib";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
python3 tests/strtod/divfive-cases.py >"$d/divfive-cases.h"
cc -nostdinc -isystem abi/musl/include -I"$d" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c tests/strtod/divfive-matrix.c -o "$d/matrix.o"
ld -static -z noexecstack -o "$d/musl" "$M/crt1.o" "$d/matrix.o" "$M/libc.a"
ld -static -z noexecstack -o "$d/velc" "$core/crt1.o" "$d/matrix.o" "$core/libvelc.a"
ld -pie -z noexecstack --dynamic-linker "$core/libc.so" -o "$d/pair" "$core/Scrt1.o" "$d/matrix.o" -L"$core" -lc
[[ $(readelf -dW "$d/pair"|awk '$2=="(NEEDED)"{print $NF}') == '[libc.so]' ]]
env -i LC_ALL=C "$d/musl" >"$d/ref";env -i LC_ALL=C "$d/velc" >"$d/native"
env -i LC_ALL=C "$d/pair" >"$d/owned";env -i LC_ALL=C "$M/libc.so" "$d/pair" >"$d/pinned"
for result in native owned pinned;do cmp "$d/ref" "$d/$result";done
grep -qx 'rows=5600' "$d/ref"
echo 'Finite decimal division: 5600 result/end/errno/fenv comparisons exact in static and same PIE'
