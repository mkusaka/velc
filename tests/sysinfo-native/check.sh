#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
r=$(realpath "${1:-target/velc}");m="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
"$m" -O2 -fPIE -Wall -Wextra -Werror -c tests/sysinfo-native/smoke.c -o "$d/app.o"
"$m" -static -no-pie "$d/app.o" -o "$d/musl"
ld -static -z noexecstack -Map "$d/map" "$r/crt1.o" "$d/app.o" "$r/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(linux.o)' "$d/map";[[ -z $(nm -u "$d/velc") ]]
! readelf -ldW "$r/libc.so"|grep -Eq 'NEEDED|INTERP'
"$m" -pie "-Wl,--dynamic-linker,$d/loader" "$d/app.o" -o "$d/owned"
[[ $(readelf -dW "$d/owned"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p') == libc.so ]]
before=$(sha256sum "$d/owned")
for i in musl velc;do
 so="$r/libc.so";if [[ $i == musl ]];then so="$MUSL_SO";fi
 ln -sfn "$(realpath "$so")" "$d/loader"
 for f in static owned;do
  x="$d/$i";if [[ $f == owned ]];then x="$d/owned";fi
  rc=0;timeout --kill-after=2 12 env -i LC_ALL=C "$x" >"$d/$i-$f.out"||rc=$?
  [[ $rc == 106 && $(sha256sum "$d/owned") == "$before" ]];cmp "$d/musl-static.out" "$d/$i-$f.out"
 done
done
for f in "$MUSL_SO" "$r/libc.so";do
 readelf --dyn-syms -W "$f"|awk '$4=="FUNC" && $5=="WEAK" && $6=="DEFAULT" && $8=="sysinfo"{ok=1} END{exit !ok}'
done
for lang in c c++;do
 if [[ $lang == c ]];then compiler=cc;std=c11;else compiler=c++;std=c++17;fi
 "$compiler" -x "$lang" -std="$std" -U_GNU_SOURCE -nostdinc -Werror -Wall -Wextra -c tests/sysinfo-native/sdk.c -Iabi/musl/include -o "$d/sdk.o"
 "$compiler" -x "$lang" -std="$std" -U_GNU_SOURCE -nostdinc -Werror -Wall -Wextra -c tests/sysinfo-native/sdk.c -I"$MUSL_PREFIX/include" -o "$d/ref.o"
 cmp "$d/sdk.o" "$d/ref.o"
done
echo "PASS native $(cat "$d/velc-owned.out"); same-object static and owned PIE"
