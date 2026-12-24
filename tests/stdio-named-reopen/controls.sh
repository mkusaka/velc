#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname "$0")" && pwd)
source "$here/../../tools/env.sh"
core=$(realpath "${1:?compiled candidate target}")
test "$#" = 1
w=$(mktemp -d); trap 'rm -rf -- "$w"' EXIT
cd "$w"
m="$MUSL_PREFIX/lib"
"$MUSL_PREFIX/bin/musl-gcc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fno-pie -c "$here/controls.c" -o common.o
wrap=(--wrap=lseek --wrap=__lseek)
ld -static -z noexecstack "${wrap[@]}" -o pinned "$m/crt1.o" common.o "$m/libc.a"
ld -static -z noexecstack "${wrap[@]}" -Map owned.map -o owned "$core/crt1.o" common.o "$core/libvelc.a"
grep -F "$core/libvelc.a(stdio.o)" owned.map >/dev/null
for x in pinned owned; do
    timeout --kill-after=1s 8s env -i LC_ALL=C "./$x" >"$x.out" 2>"$x.err" || { cat "$x.err" >&2; exit 1; }
    test ! -s "$x.err"
done
cmp pinned.out owned.out
test "$(wc -l <owned.out)" = 4
cat owned.out
echo 'PASS named reopen: a failing rewind of a descriptor, callback and memory streams agree with musl'
