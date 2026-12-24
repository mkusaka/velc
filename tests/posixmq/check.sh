#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
r=$(realpath "${1:-target/velc}");m="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
"$m" -O2 -fPIE -Wall -Wextra -Werror -c tests/posixmq/smoke.c -o "$d/app.o"
"$m" -static -no-pie "$d/app.o" -o "$d/musl"
ld -static -z noexecstack -Map "$d/map" "$r/crt1.o" "$d/app.o" "$r/libvelc.a" -o "$d/velc"
! readelf -ldW "$d/velc"|grep -Eq 'NEEDED|INTERP'
grep -Fq 'libvelc.a(posixmq.o)' "$d/map";[[ -z $(nm -u "$d/velc") ]]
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
  [[ $rc == 91 && $(sha256sum "$d/owned") == "$before" ]];cmp "$d/musl-static.out" "$d/$i-$f.out"
 done
done
expected='mq_close mq_getattr mq_open mq_receive mq_send mq_setattr mq_timedreceive mq_timedsend mq_unlink'
ar p "$r/libvelc.a" posixmq.o >"$d/release.o"
[[ $(readelf -sW "$d/release.o"|awk '$5=="GLOBAL" && $6=="DEFAULT" && $7!="UND"{print $8}'|sort|xargs) == "$expected" ]]
readelf -sW "$d/release.o"|grep 'GLOBAL HIDDEN.*__velc_mq_open_impl'
for word in $expected;do
 for f in "$MUSL_SO" "$r/libc.so";do
  readelf --dyn-syms -W "$f"|awk -v n="$word" '$8==n && $4=="FUNC" && $5=="GLOBAL" && $6=="DEFAULT" && $7!="UND"{found=1} END {exit !found}'
 done
done
for lang in c c++;do
 if [[ $lang == c ]];then compiler=cc;std=c11;else compiler=c++;std=c++17;fi
 opts=(-x "$lang" -std="$std" -D_GNU_SOURCE -nostdinc -Werror -Wall -Wextra -c tests/posixmq/sdk.c)
 "$compiler" "${opts[@]}" -Iabi/musl/include -o "$d/sdk-$lang.o"
 "$compiler" "${opts[@]}" -I"$MUSL_PREFIX/include" -o "$d/ref-$lang.o"
 cmp "$d/sdk-$lang.o" "$d/ref-$lang.o"
 [[ $(nm -u "$d/sdk-$lang.o"|awk '{print $2}'|sort|xargs) == "$expected" ]]
done
src=crates/velc-posixmq/src/standalone.rs
sed "s/if first==b'\/' {1} else {0}/if first==b'\/' {0} else {1}/" "$src" >"$d/mutation.rs"
! cmp -s "$src" "$d/mutation.rs"
opts=(--crate-name velc_posixmq --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings)
if verus --output-json --compile "${opts[@]}" -o "$d/mutation.o" "$d/mutation.rs" >"$d/mutation.json" 2>"$d/mutation.err";then exit 1;fi
[[ ! -f "$d/mutation.o" ]];grep -q 'postcondition not satisfied' "$d/mutation.err"
echo "PASS native $(cat "$d/velc-owned.out"); same-object static and owned PIE"
