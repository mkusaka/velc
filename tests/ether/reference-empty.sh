#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
d=$(realpath "${1:-target/velc}")
s=$(mktemp -d)
trap 'rm -rf -- "$s"' EXIT
f=tests/ether/reference-empty.c
ccm=$MUSL_PREFIX/bin/musl-gcc
"$ccm" -std=c11 -O2 -fPIE -Wall -Wextra -Werror -c "$f" -o "$s/main.o"
for spec in 'c c11' 'c++ c++17'; do
    read -r lang std <<< "$spec"
    for headers in "$ROOT/abi/musl/include" "$MUSL_PREFIX/include"; do
        cc -x "$lang" -std="$std" -Wall -Wextra -Werror -nostdinc \
            -isystem "$(cc -print-file-name=include)" -isystem "$headers" -fsyntax-only "$f"
    done
done
for owner in "$d" "$MUSL_PREFIX/lib"; do
    lib=$owner/libvelc.a
    [[ $owner != "$MUSL_PREFIX/lib" ]] || lib=$owner/libc.a
    ld -static -z noexecstack -o "$s/static" "$owner/crt1.o" "$s/main.o" "$lib"
    ! readelf -lW "$s/static" | grep -Eq 'INTERP|DYNAMIC'
    test -z "$(nm -u "$s/static")"
    env -i "$s/static"
    for name in ether_line ether_ntohost ether_hostton; do
        readelf --dyn-syms -W "$owner/libc.so" | awk -v n="$name" '
            $4=="FUNC" && $5=="GLOBAL" && $6=="DEFAULT" && $7!="UND" && $8==n {k++}
            END {exit k!=1}'
        readelf --syms -W "$lib" | awk -v n="$name" '
            $4=="FUNC" && $5=="GLOBAL" && $6=="DEFAULT" && $7!="UND" && $8==n {k++}
            END {exit k!=1}'
        bytes=$(objdump -d --disassemble="$name" "$s/static" | awk '
            /^[[:space:]]*[0-9a-f]+:/ {
                for (i=2; i<=NF && $i ~ /^[0-9a-f][0-9a-f]$/; ++i) printf "%s",$i
            }')
        test "$bytes" = b8ffffffffc3
    done
done
"$ccm" -pie "-Wl,--dynamic-linker,$d/libc.so" "$s/main.o" -o "$s/pie"
test "$(readelf -dW "$s/pie" | grep -c '(NEEDED)')" = 1
readelf -dW "$s/pie" | grep -F 'Shared library: [libc.so]' >/dev/null
readelf -lW "$s/pie" | grep -F "[Requesting program interpreter: $d/libc.so]" >/dev/null
! readelf -rW "$s/pie" | grep -q R_X86_64_COPY
env -i "$s/pie"
env -i "$MUSL_SO" "$s/pie"
sha256sum "$s/main.o"
echo 'PASS ether reference-empty ABI: 48 unchanged-input/output/errno calls per run; same C object, two static owners and same PIE under both interpreters'
