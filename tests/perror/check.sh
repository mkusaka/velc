#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}");cc="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
"$cc" -fPIE -O2 -Wall -Wextra -Werror -c tests/perror/smoke.c -o "$d/s.o"
"$cc" -static -no-pie "$d/s.o" -o "$d/musl"
ld -static -z noexecstack -Map="$d/map" "$core/crt1.o" "$d/s.o" "$core/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(stdio.o)' "$d/map"; test -z "$(nm -u "$d/velc")"
"$cc" -pie "-Wl,--dynamic-linker,$d/provider" "$d/s.o" -o "$d/pair"
test "$(readelf -dW "$d/pair"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p')" = libc.so
for a in musl velc;do so="$MUSL_SO";if [[ $a = velc ]];then so="$core/libc.so";fi
 ln -sfn "$(realpath "$so")" "$d/provider"
 for k in static dynamic;do p="$d/$a";if [[ $k = dynamic ]];then p="$d/pair";fi
  for m in 0 1 2 3;do timeout 15 env -i LC_ALL=C "$p" "$m" >"$d/$a.$k.$m.out" 2>"$d/$a.$k.$m.err"
   test "$(wc -l <"$d/$a.$k.$m.out")" = 55
   for f in out err;do cmp "$d/musl.static.$m.$f" "$d/$a.$k.$m.$f";done
  done
 done
done
echo 'PASS perror: 220 paired outputs and statuses, stderr FILE orientation/errno and failed writes, native static and owned PIE'
