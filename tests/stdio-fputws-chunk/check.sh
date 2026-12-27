#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname "$0")" && pwd)
source "$here/../../tools/env.sh"
core=$(realpath "${1:?compiled target}")
w=$(mktemp -d); trap 'rm -rf -- "$w"' EXIT
m="$MUSL_PREFIX/lib"
"$MUSL_PREFIX/bin/musl-gcc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fno-pie -c "$here/fixture.c" -o "$w/common.o"
link() {
    local impl=$1 crt=$2 archive=$3 member=$4
    ld -static -z noexecstack -Map "$w/$impl.map" -o "$w/$impl" "$crt" "$w/common.o" "$archive"
    grep -F "$archive($member)" "$w/$impl.map" >/dev/null
    test -z "$(nm -u "$w/$impl")"
    if readelf -lW "$w/$impl" | grep -E 'INTERP|DYNAMIC'; then return 1; fi
    timeout --kill-after=1s 10s env -i LC_ALL=C "$w/$impl" >"$w/$impl.out" 2>"$w/$impl.err"
    test ! -s "$w/$impl.err"
    test "$(wc -l < "$w/$impl.out")" = 480
}
link owned "$core/crt1.o" "$core/libvelc.a" stdio-fputws.o
link pinned "$m/crt1.o" "$m/libc.a" fputws.lo
cmp "$w/owned.out" "$w/pinned.out"
sha=$(sha256sum "$w/owned.out" | cut -d ' ' -f 1)
test "$sha" = 0244aec7939b830739ca2c5265633aac1d33807f9f4a802f21ec190e4e1a5872
echo 'PASS fputws: 480 guarded fixed-reference records; payload, return, position, stream status and errno'
