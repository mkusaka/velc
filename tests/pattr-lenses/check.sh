#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
r=$(realpath "${1:-target/velc}");m="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
"$m" -O2 -fPIE -Werror -Wall -Wextra -c tests/pattr-lenses/smoke.c -o "$d/app.o"
"$m" -static -no-pie -Wl,-z,stack-size=262144 "$d/app.o" -o "$d/musl"
ld -static -z noexecstack -z stack-size=262144 -Map "$d/map" "$r/crt1.o" "$d/app.o" "$r/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(pattr.o)' "$d/map";[[ -z $(nm -u "$d/velc") ]]
! readelf -ldW "$d/velc"|grep -Eq 'NEEDED|INTERP'
! readelf -ldW "$r/libc.so"|grep -Eq 'NEEDED|INTERP'
"$m" -pie "-Wl,--dynamic-linker,$d/loader,-z,stack-size=262144" "$d/app.o" -o "$d/owned"
[[ $(readelf -dW "$d/owned"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p') == libc.so ]]
for elf in "$d/musl" "$d/velc" "$d/owned";do
 [[ $(readelf -lW "$elf"|awk '$1=="GNU_STACK"{print $6}') == 0x040000 ]]
done
before=$(sha256sum "$d/owned")
for owner in musl velc;do
 so="$r/libc.so";if [[ $owner == musl ]];then so="$MUSL_SO";fi
 ln -sfn "$(realpath "$so")" "$d/loader"
 for form in static pie;do
  x="$d/$owner";if [[ $form == pie ]];then x="$d/owned";fi
  rc=0;timeout --kill-after=2 12 env -i LC_ALL=C "$x" >"$d/$owner-$form.out"||rc=$?
  [[ $rc == 103 && $(sha256sum "$d/owned") == "$before" ]]
  cmp "$d/musl-static.out" "$d/$owner-$form.out"
 done
done
ar p "$r/libvelc.a" pattr.o >"$d/pattr.o"
readelf -sW "$d/pattr.o" | awk '$4=="FUNC" && $5=="GLOBAL" && $6=="DEFAULT" && $7!="UND"{print $8}' |sort >"$d/names"
for f in "$MUSL_SO" "$r/libc.so";do
 readelf --dyn-syms -W "$f"|awk 'FNR==NR{need[$1]=1;next} $8 in need && $4=="FUNC" && $5=="GLOBAL" && $6=="DEFAULT" && $7!="UND"{print $8}' "$d/names" -|sort >"$d/observed"
 cmp "$d/names" "$d/observed"
done
for lang in c c++;do
 if [[ $lang == c ]];then compiler=cc;std=c11;else compiler=c++;std=c++17;fi
 opts=(-x "$lang" -std="$std" -D_GNU_SOURCE -nostdinc -Werror -Wall -Wextra -c tests/pattr-lenses/sdk.c)
 "$compiler" "${opts[@]}" -Iabi/musl/include -o "$d/sdk.o"
 "$compiler" "${opts[@]}" -I"$MUSL_PREFIX/include" -o "$d/ref.o"
 cmp "$d/sdk.o" "$d/ref.o"
done
src=crates/velc-pattr/src/standalone.rs
for mutant in cross-field mask;do
 if [[ $mutant == cross-field ]];then
  sed 's/IntAttr::Policy=> a.policy=n,/IntAttr::Policy=> {a.policy=n; a.priority=n;},/' "$src" >"$d/mutation.rs"
 else
  sed 's/pack(old,128,v<<7)/pack(old,128,v<<6)/' "$src" >"$d/mutation.rs"
 fi
 ! cmp -s "$src" "$d/mutation.rs"
 if verus --output-json --compile --crate-name velc_pattr --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings -o "$d/mutation.o" "$d/mutation.rs" >"$d/mutation.json" 2>"$d/mutation.err";then exit 1;fi
 [[ ! -f "$d/mutation.o" ]];grep -Eq 'postcondition not satisfied|requires not satisfied|assertion failed' "$d/mutation.err"
done
echo "PASS $(cat "$d/velc-pie.out"); static and owned PIE"
