#!/bin/bash
set -euo pipefail;source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";core=$(realpath "${1:-target/velc}");cc="$MUSL_PREFIX/bin/musl-gcc";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
python3 tests/exec-list/generate.py "$d/calls.h";"$cc" -std=c11 -fPIC -O2 -fno-builtin -Wall -Wextra -Werror -I"$d" -c tests/exec-list/fixture.c -o "$d/app.o"
"$cc" -static "$d/app.o" -o "$d/musl-static";ld -static -z noexecstack "$core/crt1.o" "$d/app.o" "$core/libvelc.a" -o "$d/velc-static"
"$cc" -pie "-Wl,--dynamic-linker,$d/owner" -Wl,-z,now,-z,relro "$d/app.o" -o "$d/same-pie"
test "$(readelf -Wd "$d/same-pie"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p'|xargs)" = libc.so;test -z "$(nm -u "$d/velc-static")";test -z "$(readelf -Wd "$core/libc.so"|grep '(NEEDED)' || true)"
immutable=$(sha256sum "$d/same-pie")
for i in musl velc;do lib="$MUSL_SO";[[ $i != velc ]]||lib="$core/libc.so";ln -sfn "$lib" "$d/owner";for kind in static pie;do
 p="$d/$i-static";[[ $kind = static ]]||p="$d/same-pie";ln -sfn "$p" "$d/owned-runner"
 (cd "$d";timeout 35 env -i LC_ALL=C "$p" "$d" "$p") >"$d/$i-$kind.out" 2>"$d/$i-$kind.err";test ! -s "$d/$i-$kind.err"
 cmp "$d/musl-static.out" "$d/$i-$kind.out";test "$(wc -l < "$d/$i-$kind.out")" -eq 44
 if [[ $i = velc ]];then (cd "$d";env -i LC_ALL=C "$p" map-failure);fi
done;done
test "$immutable" = "$(sha256sum "$d/same-pie")"
echo 'PASS real exec lists and fd-based replacement: 42 variadic spill/sentinel/explicit-environment launches and native/legacy fd execution, both linkages, proper errno and mmap refusal'
