#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "$1");m="$MUSL_PREFIX/lib";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
c=(-nostdinc -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIE -c tests/query-image/matrix.c)
gcc -isystem abi/musl/include "${c[@]}" -o "$d/app.o"
cat >"$d/sig.c" <<'C'
#include <resolv.h>
int (*probe)(int,const char*,int,int,const unsigned char*,int,const unsigned char*,unsigned char*,int)=res_mkquery;
C
for lang in c c++;do
 cc=gcc;std=c11;[[ $lang = c ]] || { cc=g++;std=c++17; }
 for inc in abi/musl/include "$MUSL_PREFIX/include";do
  "$cc" -x "$lang" -std="$std" -nostdinc -isystem "$inc" -O2 -fPIC -Wall -Wextra -Werror -c "$d/sig.c" -o "$d/sig.o"
  if [[ $inc = abi/musl/include ]];then cp "$d/sig.o" "$d/sdk.o";else cmp "$d/sdk.o" "$d/sig.o";fi
 done
done
for mode in live fixed;do
 flags=();argv=()
 if [[ $mode = fixed ]];then flags=(--wrap=clock_gettime);argv=(fixed);fi
 ld -static -z noexecstack "${flags[@]}" "$m/crt1.o" "$d/app.o" "$m/libc.a" -o "$d/ref"
 ld -static -z noexecstack "${flags[@]}" "$core/crt1.o" "$d/app.o" "$core/libvelc.a" -o "$d/new"
 "$d/ref" "${argv[@]}" >"$d/$mode"; "$d/new" "${argv[@]}" >"$d/got";cmp "$d/$mode" "$d/got"
done
ld -pie -z noexecstack --dynamic-linker "$core/libc.so" "$core/Scrt1.o" "$d/app.o" -L"$core" -lc -o "$d/pair"
[[ $(readelf -dW "$d/pair"|awk '$2=="(NEEDED)"{print $NF}') = '[libc.so]' ]]
"$d/pair" >"$d/new-pie";"$m/libc.so" "$d/pair" >"$d/ref-pie"
cmp "$d/new-pie" "$d/live";cmp "$d/ref-pie" "$d/live"
for a in "$core/libc.so" "$m/libc.so";do
 readelf --dyn-syms -W "$a"|awk '$8=="res_mkquery" && $4=="FUNC" && $5=="WEAK" && $6=="DEFAULT" && $7!="UND" {n++} $8=="__res_mkquery"{exit 1} END{if(n!=1)exit 1}'
done
cat "$d/live" "$d/fixed"
echo 'PASS res_mkquery: 1386 private buffer cases, four live forms and two fixed-clock static forms; no resolver or transport'
