#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname "$0")" && pwd)
source "$here/../../tools/env.sh"
candidate=$(realpath "${1:?compiled candidate target}")
prior=
if (( $#==2 )); then prior=$(realpath "$2"); fi
test "$#" -le 2
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
m="$MUSL_PREFIX/lib"
"$MUSL_PREFIX/bin/musl-gcc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fno-pie -c "$here/fixture.c" -o "$out/common.o"
link() {
    local tag=$1 crt=$2 archive=$3
    ld -static -z noexecstack -Map "$out/$tag.map" -o "$out/$tag" "$crt" "$out/common.o" "$archive"
    test -z "$(nm -u "$out/$tag")"
    if readelf -lW "$out/$tag" | grep -E 'INTERP|DYNAMIC'; then return 1; fi
    timeout --kill-after=1s 10s env -i LC_ALL=C "$out/$tag" >"$out/$tag.out" 2>"$out/$tag.err"
    test ! -s "$out/$tag.err"
    test "$(wc -l <"$out/$tag.out")" = 2496
}
link candidate "$candidate/crt1.o" "$candidate/libvelc.a"
grep -F "$candidate/libvelc.a(stdio.o)" "$out/candidate.map" >/dev/null
link pinned "$m/crt1.o" "$m/libc.a"
if [[ -n "$prior" ]]; then
    link prior "$prior/crt1.o" "$prior/libvelc.a"
    grep -F "$prior/libvelc.a(stdio.o)" "$out/prior.map" >/dev/null
    cmp "$out/prior.out" "$out/candidate.out"
fi
cmp "$out/pinned.out" "$out/candidate.out"
echo 'PASS native wide cache: 2496 guarded records equal to musl'
