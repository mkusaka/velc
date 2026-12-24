#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}");M="$MUSL_PREFIX/lib";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cc -nostdinc -isystem abi/musl/include -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c tests/wire-comp/matrix.c -o "$d/matrix.o"
ld -static -z noexecstack -o "$d/musl" "$M/crt1.o" "$d/matrix.o" "$M/libc.a"
ld -static -z noexecstack -o "$d/velc" "$core/crt1.o" "$d/matrix.o" "$core/libvelc.a"
ld -pie -z noexecstack --dynamic-linker "$core/libc.so" -o "$d/pair" "$core/Scrt1.o" "$d/matrix.o" -L"$core" -lc
[[ $(readelf -dW "$d/pair"|awk '$2=="(NEEDED)"{print $NF}') == '[libc.so]' ]]
readelf -lW "$d/pair"|grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
env -i LC_ALL=C "$d/musl" >"$d/ref"; env -i LC_ALL=C "$d/velc" >"$d/native"
env -i LC_ALL=C "$d/pair" >"$d/owned"; env -i LC_ALL=C "$M/libc.so" "$d/pair" >"$d/pinned"
for f in native owned pinned;do cmp "$d/ref" "$d/$f";done
for f in "$core/libc.so" "$M/libc.so" "$d/musl" "$d/velc";do
    args=(-Ws);[[ $f != */libc.so ]] || args=(--dyn-syms -W)
    readelf "${args[@]}" "$f"|awk '$4=="FUNC"&&$5=="GLOBAL"&&$6=="DEFAULT"&&$7!="UND"&&$8=="dn_comp"{n++} END{exit n!=1}'
done
grep -qx 'rows=5760' "$d/ref"
echo 'dn_comp: 5760 ordinary synthetic name/table/capacity rows exact in static and same PIE'
