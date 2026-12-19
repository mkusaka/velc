#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
core=$(realpath "$1"); m=$MUSL_PREFIX/lib; cc="$MUSL_PREFIX/bin/musl-gcc"
"$cc" -std=c11 -O2 -fno-builtin -fPIE -Wall -Wextra -Werror -c tests/byteorder/fixture.c -o "$d/common.o"
ld -static -z noexecstack "$core/crt1.o" "$d/common.o" "$core/libvelc.a" -o "$d/owned"
ld -static -z noexecstack "$m/crt1.o" "$d/common.o" "$m/libc.a" -o "$d/reference"
"$cc" -pie "-Wl,--dynamic-linker,$core/libc.so" "$d/common.o" -o "$d/pie"
test "$(readelf -dW "$d/pie"|grep -c '(NEEDED)')" = 1
readelf -dW "$d/pie" |grep -F 'Shared library: [libc.so]' >/dev/null
for elf in "$core/libc.so" "$MUSL_SO";do
 readelf --dyn-syms -W "$elf"|awk '$8~/^(htons|ntohs|htonl|ntohl)$/ {if($4!="FUNC"||$5!="GLOBAL"||$6!="DEFAULT"||$7=="UND")exit 1;a[$8]=$2}END{if(length(a)!=4 || a["htons"]==a["ntohs"] || a["htonl"]==a["ntohl"])exit 1}'
done
"$d/reference" >"$d/r"; "$d/owned" >"$d/s"; "$d/pie" >"$d/p"; "$MUSL_SO" "$d/pie" >"$d/m"
for i in s p m;do cmp "$d/r" "$d/$i";done
cat "$d/r"
