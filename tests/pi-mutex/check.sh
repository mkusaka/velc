#!/bin/bash
# Only process-owned anonymous file; each participant runs known fixture code.
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}");ref=$(realpath "$MUSL_SO");cc="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
if readelf -ldW "$core/libc.so"|grep -Eq 'NEEDED|INTERP';then exit 1;fi
VELC_OUT="$core" bash tools/velc-cc --velc-dynamic -DVELC_TEST_PI=1 -std=c11 -O2 -Wall -Wextra -Werror -c tests/shared-wait/fixture.c -o "$d/app.o"
"$cc" -static -no-pie "$d/app.o" -o "$d/musl"
ld -static -z noexecstack -Map="$d/own.map" "$core/crt1.o" "$d/app.o" "$core/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(wait.o)' "$d/own.map";test -z "$(nm -u "$d/velc")"
"$cc" -pie "-Wl,--dynamic-linker,$d/provider" "$d/app.o" -o "$d/pie"
test "$(readelf -dW "$d/pie"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p')" = libc.so
readelf -lW "$d/pie"|grep -Fq "Requesting program interpreter: $d/provider"
h=$(sha256sum "$d/pie")
for v in musl velc;do
 so="$ref";[[ "$v" == musl ]]||so="$core/libc.so"
 ln -sfn "$so" "$d/provider";test "$(realpath "$d/provider")" = "$so"
 for p in "$v" pie;do for w in musl velc;do
   timeout -k 2 20 env -i LC_ALL=C "$d/$p" "$d/$w" > "$d/$v-$p-$w.out"
   cmp "$d/musl-musl-musl.out" "$d/$v-$p-$w.out"
 done;done
done
test "$(sha256sum "$d/pie")" = "$h"
VELC_OUT="$core" bash tools/velc-cc --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -c tests/pi-mutex/thread.c -o "$d/thread.o"
"$cc" -static -no-pie "$d/thread.o" -o "$d/thread-musl"
ld -static -z noexecstack "$core/crt1.o" "$d/thread.o" "$core/libvelc.a" -o "$d/thread-velc"
"$cc" -pie "-Wl,--dynamic-linker,$d/provider" "$d/thread.o" -o "$d/thread-pie"
test "$(readelf -dW "$d/thread-pie"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p')" = libc.so
for v in musl velc;do so="$ref";[[ $v = musl ]]||so="$core/libc.so";ln -sfn "$so" "$d/provider"
 for t in "$v" pie;do timeout -k 2 15 env -i LC_ALL=C "$d/thread-$t" > "$d/thread-$v-$t.out";cmp "$d/thread-musl-musl.out" "$d/thread-$v-$t.out";done
done
echo 'PASS non-robust PI mutexes: eight mixed static/owned-PIE processes, real kernel handoff, deadlines, recursive and errorcheck owners'
