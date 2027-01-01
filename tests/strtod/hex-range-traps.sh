#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
D=$(mktemp -d)
trap 'rm -rf "$D"' EXIT
M=$MUSL_PREFIX/lib
S=$(realpath "${1:-target/velc}")
cc -nostdinc -isystem abi/musl/include -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c tests/strtod/hex-range-traps.c -o "$D/check.o"
ld -static -z noexecstack -o "$D/musl" "$M/crt1.o" "$D/check.o" "$M/libc.a"
ld -static -z noexecstack -o "$D/velc" "$S/crt1.o" "$D/check.o" "$S/libvelc.a"
ld -pie -z noexecstack --dynamic-linker "$S/libc.so" -o "$D/pie" "$S/Scrt1.o" "$D/check.o" -L"$S" -lc
[[ $(readelf -dW "$D/pie" | awk '$2=="(NEEDED)"{print $NF}') == '[libc.so]' ]]
"$D/musl" >"$D/reference"
"$D/velc" >"$D/static"
"$D/pie" >"$D/owned"
"$M/libc.so" "$D/pie" >"$D/pinned"
for mode in static owned pinned; do diff -u "$D/reference" "$D/$mode"; done
[[ $(wc -l <"$D/reference") == 4608 ]]
echo 'PASS 4608 x87 control, trap/errno and flag outcomes against musl static and the same PIE'
