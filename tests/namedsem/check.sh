#!/usr/bin/env bash
# Opt-in: tests only high-entropy locally generated names exclusively created by the fixture.
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"; core=$(realpath "${1:-target/velc}"); cc="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
"$cc" -O2 -Wall -Wextra -Werror -fPIE -fno-builtin -c tests/namedsem/smoke.c -o "$d/smoke.o"
"$cc" -static -no-pie "$d/smoke.o" -o "$d/musl"
ld -static -z noexecstack -Map="$d/map" "$core/crt1.o" "$d/smoke.o" "$core/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(namedsem.o)' "$d/map"; test -z "$(nm -u "$d/velc")"
"$cc" -pie "-Wl,--dynamic-linker,$d/chosen" "$d/smoke.o" -o "$d/app"
test "$(readelf -dW "$d/app" | sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p')" = libc.so
test "$(readelf --dyn-syms -W "$core/libc.so" | awk '$7!="UND" && $8~/^sem_(open|close|unlink)$/ {print $8}' |sort|xargs)" = 'sem_close sem_open sem_unlink'
before=$(sha256sum "$d/app")
for impl in musl velc; do
 peer="$MUSL_PREFIX/lib/libc.so"; if [[ $impl == velc ]]; then peer="$core/libc.so"; fi
 ln -nsf "$(realpath "$peer")" "$d/chosen"; test "$(realpath "$d/chosen")" = "$(realpath "$peer")"
 for mode in static dynamic; do
    p="$d/$impl"; if [[ $mode == dynamic ]]; then p="$d/app"; fi
    rc=0; timeout 15 env -i LC_ALL=C PATH=/usr/bin:/bin "$p" >"$d/$impl.$mode" || rc=$?
    test "$rc" = 64
 done
done
test "$(sha256sum "$d/app")" = "$before"; cmp "$d/musl.static" "$d/velc.static"; cmp "$d/musl.dynamic" "$d/velc.dynamic"
echo "PASS owned named semaphores: genuine exclusive names, reference counts, permissions, fork and race, exact static and dynamic owners"
