#!/usr/bin/env bash
# Opt-in, real writes to a private queue, sem set and shmem, never using public keys.
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
core=$(realpath "${1:-target/velc}"); cc="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
"$cc" -O2 -Wall -Wextra -Werror -fno-builtin -fno-pie -c tests/sysvipc/smoke.c -o "$d/smoke.o"
"$cc" -static -no-pie "$d/smoke.o" -o "$d/musl"
ld -static -z noexecstack -Map="$d/map" "$core/crt1.o" "$d/smoke.o" "$core/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(ipc.o)' "$d/map"; test -z "$(nm -u "$d/velc")"
"$cc" -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -pie "-Wl,--dynamic-linker,$d/chosen" tests/sysvipc/smoke.c -o "$d/app"
test "$(readelf -dW "$d/app"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p')" = libc.so
for impl in musl velc; do
 if [[ "$impl" = musl ]]; then peer="$MUSL_PREFIX/lib/libc.so"; else peer="$core/libc.so"; fi
 ln -sfn "$(realpath "$peer")" "$d/chosen"; test "$(realpath "$d/chosen")" = "$(realpath "$peer")"
 for mode in static dynamic; do
  prog="$d/$impl"; if [[ $mode = dynamic ]]; then prog="$d/app"; fi
  dir="$d/$impl-$mode"; mkdir "$dir"; rc=0
  env -i LC_ALL=C PATH=/usr/bin:/bin python3 tests/sysvipc/supervise.py "$prog" "$dir" || rc=$?
  test "$rc" = 58
 done
done
echo "PASS SysV IPC_PRIVATE: exact supervised handles, cleanup, static and owned dynamic (upstream keyed cases not executed)"
