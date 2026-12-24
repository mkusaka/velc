#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "$0")" && pwd)
source "$here/../../tools/env.sh"
core=$(realpath "${1:?core directory}")
test "$#" -le 2
if [[ $# == 2 ]]; then
    w=$(realpath "$2"); test -d "$w" && test -z "$(ls -A -- "$w")"
else
    w=$(mktemp -d); trap 'rm -rf -- "$w"' EXIT
fi
cc="$MUSL_PREFIX/bin/musl-gcc"
"$cc" -std=c11 -fPIC -O2 -Wall -Wextra -Werror -fno-builtin -c "$here/query-pie.c" -o "$w/same.o"
"$cc" -pie -Wl,--hash-style=both,-z,now,-z,relro "-Wl,--dynamic-linker,$w/owner" "$w/same.o" -o "$w/query"
readelf -Wd "$w/query" > "$w/needed"
test "$(grep -c '(NEEDED)' "$w/needed")" = 1
grep -Fq 'Shared library: [libc.so]' "$w/needed"
readelf -Wr "$w/query" | awk '$5=="adjtime"{n++}END{exit n!=1}'
reference="$MUSL_SO"; candidate="$core/libc.so"
sha256sum "$w/same.o" "$w/query" "$reference" "$candidate" > "$w/inputs.sha"
for arm in reference candidate; do
    provider=${!arm}
    ln -sfnT "$provider" "$w/owner"
    test "$(realpath "$w/owner")" = "$(realpath "$provider")"
    status=0
    env -i LC_ALL=C timeout --kill-after=1s 10s "$w/query" "$provider" >"$w/$arm.out" 2>"$w/$arm.err" || status=$?
    echo "$status" > "$w/$arm.exit"
    test "$status" = 0 && test ! -s "$w/$arm.err"
    wrong=$reference
    if [[ $arm == reference ]]; then wrong=$candidate; fi
    status=0
    env -i LC_ALL=C timeout --kill-after=1s 10s "$w/query" "$wrong" >"$w/$arm.wrong.out" 2>"$w/$arm.wrong.err" || status=$?
    echo "$status" > "$w/$arm.wrong.exit"
    test "$status" = 95 && test ! -s "$w/$arm.wrong.out" && test ! -s "$w/$arm.wrong.err"
done
sha256sum -c --quiet "$w/inputs.sha"
cmp "$w/reference.out" "$w/candidate.out"
grep -Fxq 'PASS adjtime read-only query, normalized optional output and redzones' "$w/candidate.out"
echo 'PASS adjtime NULL-only read queries on same immutable owned PIE; both wrong-owner controls rejected'
