#!/bin/bash
set -euo pipefail;source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
c=$(realpath "${1:-target/velc}");t=$(mktemp -d);trap 'rm -rf "$t"' EXIT
m="$MUSL_PREFIX/bin/musl-gcc"
cc -nostdinc -isystem abi/musl/include -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIE -c tests/renameat2/fixture.c -o "$t/one.o"
"$m" -static -no-pie "$t/one.o" -o "$t/reference"
ld -static -z noexecstack -Map="$t/map" -o "$t/native" "$c/crt1.o" "$t/one.o" "$c/libvelc.a"
grep -Fq 'libvelc.a(posix.o)' "$t/map";test -z "$(nm -u "$t/native")"
"$m" -pie "-Wl,--dynamic-linker,$t/choice" "$t/one.o" -o "$t/same"
test "$(readelf -dW "$t/same"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p')" = libc.so
before=$(sha256sum "$t/same")
for who in reference native;do
 so=$MUSL_SO;[[ $who != native ]]||so=$c/libc.so;ln -sfn "$(realpath "$so")" "$t/choice"
 readelf --dyn-syms -W "$so"|awk '$8=="renameat2"&&$4=="FUNC"&&$5=="GLOBAL"&&$6=="DEFAULT"{n++} END{exit n!=1}'
 for style in static pie;do
  binary="$t/$who";[[ $style != pie ]]||binary="$t/same"
  for case in real old new;do
   path="$t/$who-$style-$case";mkdir "$path";(cd "$path"; timeout 12 "$binary" "$case") >"$path.out"
   cmp "$path.out" "$t/reference-static-$case.out"
  done
 done
done
test "$(sha256sum "$t/same")" = "$before"
for lang in c c++;do
 cc=cc;std=c11;[[ $lang == c ]]||{ cc=c++;std=c++17; }
 cat >"$t/sdk.c" <<'C'
#include <stdio.h>
#if !defined(RENAME_EXCHANGE) || RENAME_EXCHANGE != 2 || RENAME_WHITEOUT != 4 || RENAME_NOREPLACE != 1
#error missing_GNU_rename_flags
#endif
int (*f)(int,const char*,int,const char*,unsigned)=renameat2;
C
 for inc in "$MUSL_PREFIX/include" "$ROOT/abi/musl/include";do
  "$cc" -x "$lang" -std="$std" -U_GNU_SOURCE -D_GNU_SOURCE -nostdinc -isystem "$inc" -Werror -c "$t/sdk.c" -o "$t/sdk.o"
  if "$cc" -x "$lang" -std="$std" -U_GNU_SOURCE -D_POSIX_C_SOURCE=200809L -nostdinc -isystem "$inc" -Werror -c "$t/sdk.c" -o "$t/hidden.o" 2>"$t/rejected";then exit 1;fi
  grep -Fq 'missing_GNU_rename_flags' "$t/rejected"
 done
done
cat "$t/reference-static-real.out" "$t/reference-static-old.out" "$t/reference-static-new.out"
echo 'PASS renameat2: owned directory/inode swaps and both genuine syscall routes, matched static and identical PIE'
