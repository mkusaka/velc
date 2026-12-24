#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname "$0")" && pwd)
source "$here/../../tools/env.sh"
core=$(realpath "${1:?compiled candidate}")
w=$(mktemp -d); trap 'rm -rf -- "$w"' EXIT
cd "$w"
m="$MUSL_PREFIX/lib"
cc="$MUSL_PREFIX/bin/musl-gcc"
"$cc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIE -c "$here/fixture.c" -o same.o
ld -static -z noexecstack -Map pinned.map -o pinned "$m/crt1.o" same.o "$m/libc.a"
ld -static -z noexecstack -Map owned.map -o owned "$core/crt1.o" same.o "$core/libvelc.a"
grep -F "$m/libc.a(freopen.lo)" pinned.map >/dev/null
grep -F "$core/libvelc.a(stdio.o)" owned.map >/dev/null
for x in pinned owned; do
    test -z "$(nm -u "$x")"
    if readelf -lW "$x" | grep -Eq 'INTERP|DYNAMIC'; then exit 1; fi
done
"$cc" -pie "-Wl,--dynamic-linker,$w/provider" -o pair same.o
readelf -lW pair | grep -F "Requesting program interpreter: $w/provider]" >/dev/null
sha_before=$(sha256sum pair)
run() {
    local x=$1 tag=$2
    timeout --kill-after=1s 8s env -i LC_ALL=C "./$x" >"$tag.out" 2>"$tag.err" || { cat "$tag.err" >&2;return 1; }
    test ! -s "$tag.err"
    test "$(wc -l <"$tag.out")" = 2
}
run pinned pinned
run owned owned
ln -s "$m/libc.so" provider
run pair pinned-pie
rm -- provider
ln -s "$core/libc.so" provider
run pair owned-pie
test "$sha_before" = "$(sha256sum pair)"
cmp pinned.out owned.out
cmp pinned.out pinned-pie.out
cmp pinned.out owned-pie.out
test "$(sha256sum pinned.out | cut -d ' ' -f 1)" = f5bc2ee7745ef2de030edfb675a682ff071aacdf989ff7203db53a0bcd1cc023
cat pinned.out
echo 'PASS named reopen: 2 expected input ESPIPE cases, same static C object and same PIE bytes'
