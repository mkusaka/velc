#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
r=$(realpath "${1:-target/velc}");m="$MUSL_PREFIX/bin/musl-gcc";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cc -nostdinc -isystem abi/musl/include -std=c11 -fPIE -fno-builtin -O2 -Wall -Wextra -Werror -c tests/printable-long/fixture.c -o "$d/app.o"
"$m" -static -no-pie "$d/app.o" -o "$d/ref";ld -static -z noexecstack -Map "$d/link.map" "$r/crt1.o" "$d/app.o" "$r/libvelc.a" -o "$d/own"
[[ -z $(nm -u "$d/own") ]];grep -Fq 'libvelc.a(intparse.o)' "$d/link.map"
"$m" -pie "-Wl,--dynamic-linker,$d/chosen" "$d/app.o" -o "$d/pie"
[[ $(readelf -dW "$d/pie"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p') == libc.so ]]
h=$(sha256sum "$d/pie");for name in ref own;do
 so="$MUSL_SO";[[ $name != own ]]||so="$r/libc.so";ln -sfn "$(realpath "$so")" "$d/chosen"
 for e in a64l l64a;do readelf --dyn-syms -W "$so"|awk -v n="$e" '$8==n && $4=="FUNC" && $5=="GLOBAL" && $6=="DEFAULT"{k++} END{exit k!=1}';done
 for id in static pie;do a="$d/$name";[[ $id != pie ]]||a="$d/pie";timeout 12 "$a" >"$d/$name-$id.out";cmp "$d/ref-static.out" "$d/$name-$id.out";[[ $(sha256sum "$d/pie") == "$h" ]];done
done
for lang in c c++;do ccarg=cc;st=c11;[[ $lang != c++ ]]||{ ccarg=c++;st=c++17; }
 printf '#include <stdlib.h>\nlong (*fromp)(const char*)=a64l; char*(*top)(long)=l64a;\n' >"$d/sdk.c"
 for inc in "$MUSL_PREFIX/include" abi/musl/include;do
  "$ccarg" -x "$lang" -std=$st -U_GNU_SOURCE -D_XOPEN_SOURCE=700 -nostdinc -I"$inc" -Wall -Werror -c "$d/sdk.c" -o "$d/sdk.o"
  if "$ccarg" -x "$lang" -std=$st -U_GNU_SOURCE -D_POSIX_C_SOURCE=200809L -nostdinc -I"$inc" -Werror -c "$d/sdk.c" -o "$d/off.o" 2>"$d/off.log";then exit 1;fi
  grep -Eq 'a64l|l64a' "$d/off.log"
 done
done
cat "$d/ref-static.out";echo 'PASS printable long: 101696 exact rows, independent numerical and string images, static and same owned PIE'
