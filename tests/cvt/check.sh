#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}");M="$MUSL_PREFIX/lib";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
ccflags=(-nostdinc -isystem abi/musl/include -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC)
cc "${ccflags[@]}" -c tests/cvt/matrix.c -o "$d/matrix.o"
cc "${ccflags[@]}" -DCANDIDATE_EXTRA -c tests/cvt/matrix.c -o "$d/extra.o"
ld -static -z noexecstack -o "$d/musl" "$M/crt1.o" "$d/matrix.o" "$M/libc.a"
ld -static -z noexecstack -o "$d/velc" "$core/crt1.o" "$d/matrix.o" "$core/libvelc.a"
ld -static -z noexecstack -o "$d/extra-velc" "$core/crt1.o" "$d/extra.o" "$core/libvelc.a"
for kind in matrix extra;do
    ld -pie -z noexecstack --dynamic-linker "$core/libc.so" -o "$d/$kind-pie" "$core/Scrt1.o" "$d/$kind.o" -L"$core" -lc
    [[ $(readelf -dW "$d/$kind-pie"|awk '$2=="(NEEDED)"{print $NF}') == '[libc.so]' ]]
done
readelf -lW "$d/matrix-pie"|grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
env -i LC_ALL=C "$d/musl" >"$d/ref"
env -i LC_ALL=C "$d/velc" >"$d/native"
env -i LC_ALL=C "$d/matrix-pie" >"$d/pie"
env -i LC_ALL=C "$M/libc.so" "$d/matrix-pie" >"$d/ref-pie"
for f in native pie ref-pie;do cmp "$d/ref" "$d/$f";done
grep -qx 'rows=34466' "$d/ref"
# Undefined branches of the pinned code are deliberately never executed.
env -i LC_ALL=C "$d/extra-velc" >"$d/extra-native"
env -i LC_ALL=C "$d/extra-pie" >"$d/extra-owned"
cmp "$d/extra-native" "$d/extra-owned"
for provider in "$core/libc.so" "$M/libc.so";do
    readelf --dyn-syms -W "$provider" |awk '
        $4=="FUNC" && $5=="GLOBAL" && $6=="DEFAULT" && $7!="UND" && $8~/^(ecvt|fcvt|gcvt)$/{n++}
        END{exit n!=3}'
done
echo 'Decimal compatibility: 34466 defined pinned records exact (errno/fenv, static and same PIE), candidate-only bounded extensions on 16KiB guarded stack'
