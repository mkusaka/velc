#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
export VELC_OUT=$(realpath "$1")
musl=$(realpath "$2")
out=$(mktemp -d);trap 'rm -rf "$out"' EXIT
cd "$out"
sdk="$root/tools/velc-cc"
bash "$sdk" --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -c "$root/tests/psignal/fixture.c" -o pair.o
"$musl/bin/musl-gcc" -static -no-pie pair.o -o ref
bash "$sdk" pair.o -Wl,-Map=own.map -o own
bash "$sdk" --velc-dynamic pair.o -o dyn
grep -Fq 'libvelc.a(stdio.o)' own.map
test -z "$(nm -u own)"
readelf -lW dyn | grep -F "Requesting program interpreter: $VELC_OUT/libc.so]" >/dev/null
for p in ref own dyn;do
 timeout 10 env -i LC_ALL=C "./$p" >"$p.out" 2>"$p.err"
 timeout 10 env -i LC_ALL=C "./$p" closed >"$p.closed.out" 2>"$p.closed.err"
 test ! -s "$p.closed.out" && test ! -s "$p.closed.err"
done
test "$(wc -l <ref.err)" = 138
for p in own dyn;do cmp ref.err "$p.err";cmp ref.out "$p.out";done
for provider in "$VELC_OUT/libc.so" "$musl/lib/libc.so";do
 readelf --dyn-syms -W "$provider"|awk '$4=="FUNC"&&$5=="GLOBAL"&&$6=="DEFAULT"&&($8=="psiginfo"||$8=="psignal"){n++} END{exit n!=2}'
done
for inc in "$root/abi/musl/include" "$musl/include";do
 for lang in c c++;do
  compiler=cc;std=c11; [[ $lang == c ]] || { compiler=c++;std=c++17; }
  printf '#include <signal.h>\nvoid (*a)(int,const char*)=psignal;\nvoid (*b)(const siginfo_t*,const char*)=psiginfo;\n' |
   "$compiler" -std="$std" -U_GNU_SOURCE -D_POSIX_C_SOURCE=200809L -nostdinc -isystem "$inc" -fsyntax-only -Wall -Wextra -Werror -x "$lang" -
 done
done
echo 'PASS synthetic psignal and psiginfo labels, errno/orientation, failed output and POSIX SDK'
