#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
r=$(realpath "${1:-target/velc}");m="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
"$m" -O2 -fPIE -Wall -Wextra -Werror -c tests/posixshm/smoke.c -o "$d/app.o"
"$m" -static -no-pie "$d/app.o" -o "$d/musl"
ld -static -z noexecstack -Map "$d/map" "$r/crt1.o" "$d/app.o" "$r/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(namedsem.o)' "$d/map";[[ -z $(nm -u "$d/velc") ]]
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
  [[ $rc == 87 && $(sha256sum "$d/owned") == "$before" ]];cmp "$d/musl-static.out" "$d/$i-$f.out"
 done
done
for lang in c c++;do
 if [[ $lang == c ]];then cc=cc;std=c11;else cc=c++;std=c++17;fi
 "$cc" -x "$lang" -std="$std" -D_POSIX_C_SOURCE=200809L -nostdinc -Iabi/musl/include -Wall -Wextra -Werror -c tests/posixshm/sdk.c -o "$d/sdk-$lang.o"
 "$cc" -x "$lang" -std="$std" -D_POSIX_C_SOURCE=200809L -nostdinc -I"$MUSL_PREFIX/include" -Wall -Wextra -Werror -c tests/posixshm/sdk.c -o "$d/musl-$lang.o"
 cmp "$d/sdk-$lang.o" "$d/musl-$lang.o"
done
echo "PASS native $(cat "$d/velc-owned.out"); same-object static and owned PIE"
