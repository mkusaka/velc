#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
r=$(realpath "${1:-target/velc}");m="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
"$m" -O2 -fPIE -Wall -Wextra -Werror -c tests/protocol/smoke.c -o "$d/app.o"
"$m" -static -no-pie "$d/app.o" -o "$d/musl"
ld -static -z noexecstack -Map "$d/map" "$r/crt1.o" "$d/app.o" "$r/libvelc.a" -o "$d/velc"
! readelf -ldW "$d/velc"|grep -Eq 'NEEDED|INTERP'
grep -Fq 'libvelc.a(protocol.o)' "$d/map";[[ -z $(nm -u "$d/velc") ]]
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
  [[ $rc == 96 && $(sha256sum "$d/owned") == "$before" ]];cmp "$d/musl-static.out" "$d/$i-$f.out"
 done
done
expected='endprotoent getprotobyname getprotobynumber getprotoent setprotoent'
ar p "$r/libvelc.a" protocol.o >"$d/member.o"
[[ $(readelf -sW "$d/member.o"|awk '$5=="GLOBAL" && $6=="DEFAULT" && $7!="UND"{print $8}'|sort|xargs) == "$expected" ]]
[[ $(nm -u "$d/member.o"|xargs) == 'U strlen' ]]
for lang in c c++;do
 if [[ $lang == c ]];then compiler=cc;std=c11;else compiler=c++;std=c++17;fi
 for feature in -D_GNU_SOURCE -U_GNU_SOURCE;do
  "$compiler" -x "$lang" -std="$std" "$feature" -D_POSIX_C_SOURCE=200809L -nostdinc -Werror -Wall -Wextra -c tests/protocol/sdk.c -Iabi/musl/include -o "$d/sdk.o"
  "$compiler" -x "$lang" -std="$std" "$feature" -D_POSIX_C_SOURCE=200809L -nostdinc -Werror -Wall -Wextra -c tests/protocol/sdk.c -I"$MUSL_PREFIX/include" -o "$d/ref.o"
  cmp "$d/sdk.o" "$d/ref.o"
 done
done
src=crates/velc-protocol/src/standalone.rs
for mutant in cursor miss;do
 if [[ $mutant == cursor ]];then
  sed 's/Some((at,at+1))/Some((at,at))/' "$src" >"$d/mutation.rs"
 else
  sed 's/None if n!=0=>(n,Some(n-1),false)/None if n!=0=>(0,Some(n-1),false)/' "$src" >"$d/mutation.rs"
 fi
 ! cmp -s "$src" "$d/mutation.rs"
 if verus --output-json --compile --crate-name velc_protocol --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings -o "$d/mutation.o" "$d/mutation.rs" >"$d/mutation.json" 2>"$d/mutation.err";then exit 1;fi
 [[ ! -f "$d/mutation.o" ]];grep -q 'postcondition not satisfied' "$d/mutation.err"
done
echo "PASS $(cat "$d/velc-owned.out"); same-object static and owned PIE"
