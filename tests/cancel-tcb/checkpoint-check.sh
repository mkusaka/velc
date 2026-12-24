#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
core=$(realpath "${1:-target/velc}")
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
"$MUSL_PREFIX/bin/musl-gcc" -std=c11 -O2 -Wall -Wextra -Werror -fPIC     -c tests/cancel-tcb/checkpoint.c -o "$t/common.o"
ld -static -z noexecstack "$core/crt1.o" "$t/common.o" "$core/libvelc.a" -o "$t/static"
ld -pie --no-dynamic-linker -z now -z relro -z text -z noexecstack     "$core/rcrt1.o" "$t/common.o" "$core/libvelc.a" -o "$t/static-pie"
for b in "$t/static" "$t/static-pie"; do
    test -z "$(nm -u "$b")"
    ! readelf -lW "$b"|grep -q INTERP
    env -i LC_ALL=C "$b" >"$b.out"
done
cmp "$t/static.out" "$t/static-pie.out"
for n in checkpoint post_self; do
    readelf -Ws "$t/static"|awk -v n="__velc_cancel_${n}" '$5=="GLOBAL"&&$6=="HIDDEN"&&$7!="UND"&&$8==n{k++}END{exit k!=1}'
done
! readelf --dyn-syms -W "$core/libc.so"|grep -Eq ' (__velc_cancel_(mode|type|test)_metadata|__velc_cancel_(checkpoint|post_self)|pthread_(cancel|setcanceltype)|__pthread_(setcancelstate|testcancel))$'
cat "$t/static.out"
sha256sum "$t/common.o"
