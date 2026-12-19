#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname "$0")" && pwd)
source "$here/../../tools/env.sh"
candidate=$(realpath "${1:?compiled candidate target}")
prior=
if (( $#==2 )); then prior=$(realpath "$2"); fi
test "$#" -le 2
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
"$MUSL_PREFIX/bin/musl-gcc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fno-pie -c "$here/fixture.c" -o "$out/common.o"
link() {
    local tag=$1 core=$2
    ld -static -z noexecstack -Map "$out/$tag.map" -o "$out/$tag" "$core/crt1.o" "$out/common.o" "$core/libvelc.a"
    test -z "$(nm -u "$out/$tag")"
    if readelf -lW "$out/$tag" | grep -E 'INTERP|DYNAMIC'; then return 1; fi
    grep -F "$core/libvelc.a(stdio.o)" "$out/$tag.map" >/dev/null
    timeout --kill-after=1s 10s env -i LC_ALL=C "$out/$tag" >"$out/$tag.out" 2>"$out/$tag.err" || { cat "$out/$tag.err" >&2; return 1; }
    test ! -s "$out/$tag.err"
    test "$(wc -l <"$out/$tag.out")" = 1092
}
link candidate "$candidate"
if [[ -n "$prior" ]]; then
    link prior "$prior"
    cmp "$out/prior.out" "$out/candidate.out"
fi
sha=$(sha256sum "$out/candidate.out" | cut -d ' ' -f 1)
test "$sha" = 8af15ad0a5aed0826514fd3fda02260e28321344ff612101f40330a79e611f03
echo "$sha"
echo 'PASS fgetws: 1092 guarded return, cursor, terminator and errno records'
