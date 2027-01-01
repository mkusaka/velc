#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd); source "$here/../../tools/env.sh"
core=$(realpath "${1:-$ROOT/target/velc}"); m="$MUSL_PREFIX/lib"; t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
archive="$core/libvelc.a"
extra=()
if [[ $(uname -m) == aarch64 ]]; then
    archive="$core/libc.a"
    extra+=("$(gcc -print-libgcc-file-name)")
fi
for fixture in fixture wide; do
    cc -std=c11 -O2 -Wall -Wextra -Werror -nostdinc -isystem "$MUSL_PREFIX/include" -fno-builtin -fPIE -c "$here/$fixture.c" -o "$t/same.o"
    ld -static -z noexecstack "$m/crt1.o" "$t/same.o" "$m/libc.a" "${extra[@]}" -o "$t/ref"
    ld -static -z noexecstack "$core/crt1.o" "$t/same.o" "$archive" "${extra[@]}" -o "$t/owned"
    "$MUSL_PREFIX/bin/musl-gcc" -pie "-Wl,--dynamic-linker,$core/libc.so" "$t/same.o" -o "$t/pie"
    test "$(readelf -dW "$t/pie"|grep -c '(NEEDED).*\[libc.so\]')" = 1
    "$t/ref" >"$t/ref.log"; "$t/owned" >"$t/owned.log"; "$t/pie" >"$t/pie.log"; "$m/libc.so" "$t/pie" >"$t/ref-pie.log"
    for k in owned pie ref-pie; do cmp "$t/ref.log" "$t/$k.log"; done
    cat "$t/ref.log"
done
