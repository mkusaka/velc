#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
r=$(realpath "${1:-target/velc}");m="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
# Wrapped static pairs open only the pinned generated fixture table.
opts=(-O2 -fPIE -Wall -Wextra -Werror -c tests/service/smoke.c)
"$m" "${opts[@]}" -o "$d/app.o"
"$m" "${opts[@]}" -D PATH_FREE -o "$d/no-path.o"
"$m" -static -no-pie -Wl,-u,__fopen_rb_ca,--wrap=open,--wrap=__fopen_rb_ca "$d/app.o" -o "$d/musl"
ld -static -z noexecstack --wrap=open --wrap=__fopen_rb_ca -Map "$d/map" "$r/crt1.o" "$d/app.o" "$r/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(netdb.o)' "$d/map";[[ -z $(nm -u "$d/velc") ]]
! readelf -ldW "$d/velc"|grep -Eq 'NEEDED|INTERP'
! readelf -ldW "$r/libc.so"|grep -Eq 'NEEDED|INTERP'
table="$PWD/tests/service/table.txt"
for owner in musl velc;do
 rc=0;timeout --kill-after=2 14 env -i LC_ALL=C "$d/$owner" "$table" >"$d/$owner-static.out"||rc=$?
 [[ $rc == 99 ]];cmp "$d/musl-static.out" "$d/$owner-static.out"
done
# The production musl hidden opener is not dynamically interposable. The
# unchanged PIE covers only path-free branches with kernel opens denied.
"$m" -pie "-Wl,--dynamic-linker,$d/loader" "$d/no-path.o" -o "$d/owned"
[[ $(readelf -dW "$d/owned"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p') == libc.so ]]
before=$(sha256sum "$d/owned")
for owner in musl velc;do
 so="$r/libc.so";if [[ $owner == musl ]];then so="$MUSL_SO";fi
 ln -sfn "$(realpath "$so")" "$d/loader"
 rc=0;timeout --kill-after=2 14 env -i LC_ALL=C "$d/owned" >"$d/$owner-pie.out"||rc=$?
 [[ $rc == 99 && $(sha256sum "$d/owned") == "$before" ]]
 cmp "$d/musl-pie.out" "$d/$owner-pie.out"
done
for lang in c c++;do
 if [[ $lang == c ]];then compiler=cc;std=c11;else compiler=c++;std=c++17;fi
 for mode in gnu bsd posix;do
  cfg=(-U_GNU_SOURCE -U_BSD_SOURCE)
  case "$mode" in gnu) cfg+=(-D_GNU_SOURCE);; bsd) cfg+=(-D_BSD_SOURCE);; esac
  sdk=(-x "$lang" -std="$std" "${cfg[@]}" -D_POSIX_C_SOURCE=200809L -nostdinc -Werror -Wall -Wextra -c tests/service/sdk.c)
  "$compiler" "${sdk[@]}" -Iabi/musl/include -o "$d/sdk.o"
  "$compiler" "${sdk[@]}" -I"$MUSL_PREFIX/include" -o "$d/ref.o"
  cmp "$d/sdk.o" "$d/ref.o"
 done
done
mkdir "$d/mutation"
for mode in room retry;do
 cp crates/velc-netdb/src/*.rs "$d/mutation/"
 case "$mode" in
 room) sed -i 's/let used=pad+16;/let used=pad+17;/' "$d/mutation/service.rs";;
 retry) sed -i 's/{status!=0}/{status==0}/' "$d/mutation/service.rs";;
 esac
 ! cmp -s crates/velc-netdb/src/service.rs "$d/mutation/service.rs"
 if verus --output-json --compile --crate-name velc_netdb --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings -o "$d/mutation.o" "$d/mutation/standalone.rs" >"$d/mutation.json" 2>"$d/mutation.err";then exit 1;fi
 [[ ! -f "$d/mutation.o" ]];grep -q 'postcondition not satisfied' "$d/mutation.err"
done
echo "PASS static synthetic $(cat "$d/velc-static.out"); sealed no-open PIE $(cat "$d/velc-pie.out")"
