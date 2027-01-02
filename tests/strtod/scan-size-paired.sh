#!/usr/bin/env bash
set -euo pipefail
if [[ $(uname -m) == x86_64 ]]; then
    source tools/env.sh
    export MUSL=$MUSL_PREFIX SDK=$PWD/target/velc
fi
S=$SDK
[[ ! -f $S/lib/crt1.o ]] || S=$S/lib
M=$MUSL/lib
archive=$S/libvelc.a
[[ -f $archive ]] || archive=$S/libc.a
D=$(mktemp -d)
trap 'rm -rf "$D"' EXIT
cc -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -nostdinc -isystem "$MUSL/include" \
    -isystem "$(cc -print-file-name=include)" -c tests/wctype/smoke.c -o "$D/wctype.o"
libgcc=$(cc -print-libgcc-file-name)
ld -static -z noexecstack -o "$D/ref" "$M/crt1.o" "$D/wctype.o" --start-group "$M/libc.a" "$libgcc" --end-group
ld -static -z noexecstack -o "$D/candidate" "$S/crt1.o" "$D/wctype.o" --start-group "$archive" "$libgcc" --end-group
ld -pie -z noexecstack --dynamic-linker "$S/libc.so" -o "$D/pair" "$S/Scrt1.o" "$D/wctype.o" -L"$S" -lc
[[ $(readelf -dW "$D/pair" | awk '$2=="(NEEDED)" {print $NF}') == '[libc.so]' ]]
run() {
    local output=$1 status=0
    shift
    env -i LC_ALL=C "$@" >"$D/$output.out" || status=$?
    [[ $status == 53 ]]
}
run ref "$D/ref"
run static "$D/candidate"
run candidate "$D/pair"
run pinned "$M/libc.so" "$D/pair"
for out in static candidate pinned; do cmp "$D/ref.out" "$D/$out.out"; done
printf 'PASS wide classification and locale aliases over all code points in C and C.UTF-8, static and same PIE: '
head -n 1 "$D/ref.out"

python3 tests/strtod/link-parity-survey.py
