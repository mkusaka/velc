#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}"); M="$MUSL_PREFIX/lib"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cc -nostdinc -isystem abi/musl/include -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c tests/strtod/reduced-pc-heldout.c -o "$d/matrix.o"
ld -static -z noexecstack -o "$d/musl" "$M/crt1.o" "$d/matrix.o" "$M/libc.a"
ld -static -z noexecstack -o "$d/velc" "$core/crt1.o" "$d/matrix.o" "$core/libvelc.a"
ld -pie -z noexecstack --dynamic-linker "$core/libc.so" -o "$d/pair" "$core/Scrt1.o" "$d/matrix.o" -L"$core" -lc
[[ $(readelf -dW "$d/pair"|awk '$2=="(NEEDED)"{print $NF}') == '[libc.so]' ]]
for seed in 3205594171 1865056789;do
    env -i LC_ALL=C "$d/musl" "$seed" >"$d/ref";env -i LC_ALL=C "$d/velc" "$seed" >"$d/native"
    env -i LC_ALL=C "$d/pair" "$seed" >"$d/owned";env -i LC_ALL=C "$M/libc.so" "$d/pair" "$seed" >"$d/pinned"
    for result in native owned pinned;do cmp "$d/ref" "$d/$result";done
    grep -qx 'rows=28800' "$d/ref"
done
echo '57600 reduced/full-PC binary80 held-out narrow/wide/strict C and C.UTF-8 records exact'
