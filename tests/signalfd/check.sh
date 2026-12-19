#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
r=$(realpath "${1:-target/velc}");m="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
"$m" -O2 -fPIE -Wall -Wextra -Werror -c tests/signalfd/smoke.c -o "$d/app.o"
"$m" -static -no-pie "$d/app.o" -o "$d/musl"
ld -static -z noexecstack -Map "$d/map" "$r/crt1.o" "$d/app.o" "$r/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(event.o)' "$d/map";[[ -z $(nm -u "$d/velc") ]]
! readelf -ldW "$d/velc"|grep -Eq 'NEEDED|INTERP'
! readelf -ldW "$r/libc.so"|grep -Eq 'NEEDED|INTERP'
"$m" -pie "-Wl,--dynamic-linker,$d/loader" "$d/app.o" -o "$d/owned"
[[ $(readelf -dW "$d/owned"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p') == libc.so ]]
before=$(sha256sum "$d/owned")
for owner in musl velc;do
 so="$r/libc.so";if [[ $owner == musl ]];then so="$MUSL_SO";fi
 ln -sfn "$(realpath "$so")" "$d/loader"
 for form in static pie;do
  x="$d/$owner";if [[ $form == pie ]];then x="$d/owned";fi
  for route in modern legacy;do
   cfg=();if [[ $route == legacy ]];then cfg=(legacy);fi
   rc=0;timeout --kill-after=2 12 env -i LC_ALL=C "$x" "${cfg[@]}" >"$d/$owner-$form-$route.out"||rc=$?
   [[ $rc == 101 && $(sha256sum "$d/owned") == "$before" ]]
   cmp "$d/musl-static-$route.out" "$d/$owner-$form-$route.out"
  done
 done
done
for lang in c c++;do
 if [[ $lang == c ]];then compiler=cc;std=c11;else compiler=c++;std=c++17;fi
 opts=(-x "$lang" -std="$std" -D_POSIX_C_SOURCE=200809L -U_GNU_SOURCE -nostdinc -Werror -Wall -Wextra -c tests/signalfd/sdk.c)
 "$compiler" "${opts[@]}" -Iabi/musl/include -o "$d/sdk.o"
 "$compiler" "${opts[@]}" -I"$MUSL_PREFIX/include" -o "$d/ref.o"
 cmp "$d/sdk.o" "$d/ref.o"
done
src=crates/velc-event/src/standalone.rs
sed 's/\[signed_word(fd),signal_set,8,if modern/[signed_word(fd),signal_set,16,if modern/' "$src" >"$d/mutation.rs"
! cmp -s "$src" "$d/mutation.rs"
if verus --output-json --compile --crate-name velc_event --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings -o "$d/mutation.o" "$d/mutation.rs" >"$d/mutation.json" 2>"$d/mutation.err";then exit 1;fi
[[ ! -f "$d/mutation.o" ]];grep -q 'postcondition not satisfied' "$d/mutation.err"
cat "$d/velc-pie-modern.out" "$d/velc-pie-legacy.out"
echo "PASS signalfd paired static and owned PIE in both real kernel syscall routes"
