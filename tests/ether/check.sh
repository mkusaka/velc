#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
candidate=$(realpath "${1:-target/velc}")
s=$(mktemp -d)
trap 'rm -rf -- "$s"' EXIT
f=tests/ether/fixture.c
"$MUSL_PREFIX/bin/musl-gcc" -fPIC -O2 -Wall -Wextra -Werror -c "$f" -o "$s/common.o"
for language in c c++; do
    flags=(-std=c11)
    [[ $language != c++ ]] || flags=(-std=c++17)
    cc -x "$language" "${flags[@]}" -Wall -Wextra -Werror -nostdinc -isystem "$(cc -print-file-name=include)" \
       -isystem "$ROOT/abi/musl/include" -fsyntax-only "$f"
done
ld -static -z noexecstack -o "$s/velc-static" "$candidate/crt1.o" "$s/common.o" "$candidate/libvelc.a"
ld -static -z noexecstack -o "$s/musl-static" "$MUSL_PREFIX/lib/crt1.o" "$s/common.o" "$MUSL_PREFIX/lib/libc.a"
for owner in musl velc; do
    so=$candidate/libc.so
    [[ $owner != musl ]] || so=$MUSL_SO
    "$MUSL_PREFIX/bin/musl-gcc" -pie "-Wl,--dynamic-linker,$so" "$s/common.o" -o "$s/$owner-pie"
    test "$(readelf -dW "$s/$owner-pie"|grep -c '(NEEDED)')" = 1
    test "$(readelf -dW "$s/$owner-pie"|grep -c '(NEEDED).*\[libc.so\]')" = 1
    readelf -lW "$s/$owner-pie"|grep -F "[Requesting program interpreter: $so]" >/dev/null
    ! readelf -rW "$s/$owner-pie"|grep -q 'R_X86_64_COPY'
    ! readelf -lW "$s/$owner-static"|grep -Eq 'INTERP|DYNAMIC'
    test -z "$(nm -u "$s/$owner-static")"
    for type in static pie; do
        env -i LC_ALL=C "$s/$owner-$type" >"$s/$owner-$type.out"
        cmp "$s/musl-static.out" "$s/$owner-$type.out" || {
            echo "Ethernet differential failed: $owner-$type"; exit 1;
        }
    done
done
for owner in "$candidate/libc.so" "$MUSL_SO"; do
    for name in ether_aton ether_aton_r ether_ntoa ether_ntoa_r; do
        readelf --dyn-syms -W "$owner"|awk -v n="$name" '$4=="FUNC"&&$5=="GLOBAL"&&$6=="DEFAULT"&&$7!="UND"&&$8==n{k++}END{exit k!=1}'
    done
    for name in in6addr_any in6addr_loopback; do
        readelf --dyn-syms -W "$owner"|awk -v n="$name" '$3==16&&$4=="OBJECT"&&$5=="GLOBAL"&&$6=="DEFAULT"&&$7!="UND"&&$8==n{k++}END{exit k!=1}'
    done
done
sha256sum "$s/common.o" "$s/musl-static.out"
wc -c <"$s/musl-static.out"
test "$(wc -c <"$s/musl-static.out")" -eq 1352210
echo 'PASS Ethernet: 1352210 bytes; four same-object static and owned PIE observations plus strong function/data ABI'
