#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
r=$(realpath "${1:-target/velc}");m="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
"$m" -O2 -fPIE -Wall -Wextra -Werror -c tests/sysconf-capacity/smoke.c -o "$d/app.o"
"$m" -static -no-pie "$d/app.o" -o "$d/musl"
ld -static -z noexecstack -Map "$d/map" "$r/crt1.o" "$d/app.o" "$r/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(linux.o)' "$d/map";[[ -z $(nm -u "$d/velc") ]]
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
  rc=0;timeout --kill-after=2 12 env -i LC_ALL=C "$x" >"$d/$owner-$form.out"||rc=$?
  [[ $rc == 104 && $(sha256sum "$d/owned") == "$before" ]]
  cmp "$d/musl-static.out" "$d/$owner-$form.out"
 done
done
for lang in c c++;do
 if [[ $lang == c ]];then compiler=cc;std=c11;else compiler=c++;std=c++17;fi
 opts=(-x "$lang" -std="$std" -D_GNU_SOURCE -nostdinc -Werror -Wall -Wextra -c tests/sysconf-capacity/sdk.c)
 "$compiler" "${opts[@]}" -Iabi/musl/include -o "$d/sdk.o"
 "$compiler" "${opts[@]}" -I"$MUSL_PREFIX/include" -o "$d/ref.o"
 cmp "$d/sdk.o" "$d/ref.o"
done
mkdir "$d/mutation"
for mutant in memory model;do
 cp crates/velc-linux/src/*.rs "$d/mutation/"
 if [[ $mutant == memory ]];then
  sed -i 's/free.wrapping_add(buffers)/buffers.wrapping_add(buffers)/' "$d/mutation/checks.rs"
 else
  sed -i 's/127|178|239=>ExtraConf::Constant(1),/127|178|239=>ExtraConf::Constant(-1),/' "$d/mutation/checks.rs"
 fi
 ! cmp -s crates/velc-linux/src/checks.rs "$d/mutation/checks.rs"
 if verus --output-json --compile --crate-name velc_linux --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings -o "$d/mutation.o" "$d/mutation/standalone.rs" >"$d/mutation.json" 2>"$d/mutation.err";then exit 1;fi
 [[ ! -f "$d/mutation.o" ]];grep -q 'postcondition not satisfied' "$d/mutation.err"
done
echo "PASS $(cat "$d/velc-pie.out"); static and owned PIE"
