#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
lib=$(realpath "${1:?Velc archive and interpreter directory}")
musl=$(realpath "${2:?musl prefix}")
archive=$lib/libvelc.a
if [[ ! -f $archive ]]; then archive=$lib/libc.a; fi
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
cd "$out"
cc="$musl/bin/musl-gcc"
"$cc" -O2 -fPIC -fno-builtin -Wall -Wextra -Werror -c "$here/unicode.c" -o unicode.o
"$cc" -static -no-pie unicode.o -o musl
gcc -static -no-pie -nostdlib -o velc "$lib/crt1.o" unicode.o \
    -Wl,--start-group "$archive" -lgcc -lgcc_eh -Wl,--end-group
for kind in musl velc; do
    ! readelf -lW "$kind" | grep -q INTERP
    env -i LC_ALL=C "./$kind" > "$kind.static"
done
"$cc" -pie unicode.o -o pair
env -i LC_ALL=C "$musl/lib/libc.so" ./pair > musl.pie
env -i LC_ALL=C "$lib/libc.so" ./pair > velc.pie
[[ $(wc -l <musl.static) == $((1502 + 84*94 + 93*94 + 3*6879 + 3)) ]]
for file in velc.static musl.pie velc.pie; do cmp musl.static "$file"; done
echo 'PASS UTF-8/UTF-16 and JIS/KSC: every scalar, guarded cells and JIS reverse mappings, and overlapping UTF input in static and owned PIE'
