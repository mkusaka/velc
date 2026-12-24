#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "$1");m="$MUSL_PREFIX/lib";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cc -nostdinc -isystem abi/musl/include -std=c11 -fno-builtin -fPIE -O2 -Wall -Wextra -Werror -c tests/round-abi/matrix.c -o "$d/app.o"
ld -static -z noexecstack "$m/crt1.o" "$d/app.o" "$m/libc.a" -o "$d/ref"
ld -static -z noexecstack "$core/crt1.o" "$d/app.o" "$core/libvelc.a" -o "$d/native"
ld -pie -z noexecstack --dynamic-linker "$core/libc.so" "$core/Scrt1.o" "$d/app.o" -L"$core" -lc -o "$d/pie"
[[ $(readelf -dW "$d/pie"|awk '$2=="(NEEDED)"{print $NF}') = '[libc.so]' ]]
"$d/ref" >"$d/r";"$d/native" >"$d/a";"$d/pie" >"$d/b";"$m/libc.so" "$d/pie" >"$d/c"
for s in a b c;do cmp "$d/r" "$d/$s";done;cat "$d/r"
echo 'PASS 12 distinct ordinary math, byte-search and allocation addresses; 5632 independent signed cell values match on static and same PIE'
