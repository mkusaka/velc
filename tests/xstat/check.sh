#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
core=$(realpath "$1"); d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
m=$MUSL_PREFIX/bin/musl-gcc
"$m" -Wall -Wextra -Werror -fPIC -O2 -c tests/xstat/fixture.c -o "$d/c.o"
cc -nostdinc -isystem "$(cc -print-file-name=include)" -isystem abi/musl/include -fsyntax-only tests/xstat/fixture.c
ld -static -z noexecstack "$core/crt1.o" "$d/c.o" "$core/libvelc.a" -o "$d/velc-static"
"$m" -static -no-pie "$d/c.o" -o "$d/musl-static"
"$m" -pie "-Wl,--dynamic-linker,$d/chosen" "$d/c.o" -o "$d/pie"
for mode in static pie; do
 for owner in musl velc; do
  name=$owner-$mode
  exe=$d/$name
  if [[ $mode == pie ]]; then
   exe=$d/pie; so=$MUSL_SO; [[ $owner != velc ]] || so=$core/libc.so
   ln -sfn "$so" "$d/chosen"
  fi
  mkdir "$d/$name.work"; (cd "$d/$name.work"; env -i "$exe")
 done
done
echo 'PASS pinned legacy stat/mknod/lchmod: both providers, static and same owned PIE'
for n in __xstat __lxstat __fxstat __fxstatat __xmknod __xmknodat lchmod; do
 for so in "$core/libc.so" "$MUSL_SO"; do
  readelf --dyn-syms -W "$so"|awk -v n="$n" '$4=="FUNC"&&$5=="GLOBAL"&&$6=="DEFAULT"&&$7!="UND"&&$8==n{k++}END{exit k!=1}'
 done
done
