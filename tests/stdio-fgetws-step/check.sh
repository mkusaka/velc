#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname "$0")" && pwd)
source "$here/../../tools/env.sh"
candidate=$(realpath "${1:?compiled candidate target}")
test "$#" = 1
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
m="$MUSL_PREFIX/lib"
"$MUSL_PREFIX/bin/musl-gcc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c "$here/fixture.c" -o "$out/common.o"
link() {
    local tag=$1 crt=$2 archive=$3
    gcc -static -no-pie -nostdlib -Wl,-z,noexecstack,-Map,"$out/$tag.map" \
        -o "$out/$tag" "$crt" "$out/common.o" -Wl,--start-group "$archive" -lgcc -lgcc_eh -Wl,--end-group
    test -z "$(nm -u "$out/$tag")"
    if readelf -lW "$out/$tag" | grep -E 'INTERP|DYNAMIC'; then return 1; fi
}
run() {
    local tag=$1 lines=$2; shift 2
    timeout --kill-after=1s 10s env -i LC_ALL=C "$out/$tag" "$@" >"$out/$tag.out" 2>"$out/$tag.err" || { cat "$out/$tag.err" >&2; return 1; }
    test ! -s "$out/$tag.err"
    test "$(wc -l <"$out/$tag.out")" = "$lines"
}
archive=$candidate/libvelc.a
if [[ ! -f $archive ]]; then archive=$candidate/libc.a; fi
link candidate "$candidate/crt1.o" "$archive"
grep -F "$archive(stdio-" "$out/candidate.map" >/dev/null
link pinned "$m/crt1.o" "$m/libc.a"
run pinned 1056
run candidate 1056
cmp "$out/pinned.out" "$out/candidate.out"
run candidate 288 negative
"$MUSL_PREFIX/bin/musl-gcc" -pie "$out/common.o" -o "$out/pair"
for loader in "$m/libc.so" "$candidate/libc.so"; do
    timeout --kill-after=1s 10s env -i LC_ALL=C "$loader" "$out/pair" >"$out/pair.out"
    cmp "$out/pinned.out" "$out/pair.out"
done
echo 'PASS fgetws: 1056 guarded records per static and owned PIE run, 288 rejected or empty sizes'
