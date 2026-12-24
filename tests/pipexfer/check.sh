#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
r=$(realpath "${1:-target/velc}");m="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
"$m" -O2 -fPIE -Wall -Wextra -Werror -c tests/pipexfer/smoke.c -o "$d/app.o"
"$m" -static -no-pie "$d/app.o" -o "$d/musl"
ld -static -z noexecstack -Map "$d/map" "$r/crt1.o" "$d/app.o" "$r/libvelc.a" -o "$d/velc"
! readelf -ldW "$d/velc"|grep -Eq 'NEEDED|INTERP'
grep -Fq 'libvelc.a(filexfer.o)' "$d/map";[[ -z $(nm -u "$d/velc") ]]
! readelf -ldW "$r/libc.so"|grep -Eq 'NEEDED|INTERP'
"$m" -pie "-Wl,--dynamic-linker,$d/loader" "$d/app.o" -o "$d/owned"
[[ $(readelf -dW "$d/owned"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p') == libc.so ]]
before=$(sha256sum "$d/owned")
for i in musl velc;do
 so="$r/libc.so";if [[ $i == musl ]];then so="$MUSL_SO";fi
 ln -sfn "$(realpath "$so")" "$d/loader"
 for f in static owned;do
  x="$d/$i";if [[ $f == owned ]];then x="$d/owned";fi
  w="$d/$i-$f-cwd";mkdir "$w"
  rc=0;(cd "$w" && timeout --kill-after=2 12 env -i LC_ALL=C "$x") >"$d/$i-$f.out"||rc=$?
  [[ $rc == 92 && $(sha256sum "$d/owned") == "$before" ]];cmp "$d/musl-static.out" "$d/$i-$f.out"
 done
done
for sym in splice tee vmsplice; do
 for f in "$MUSL_SO" "$r/libc.so"; do
   readelf --dyn-syms -W "$f" | awk -v n="$sym" '$8==n && $4=="FUNC" && $5=="GLOBAL" && $6=="DEFAULT" && $7!="UND"{found=1} END{exit !found}'
 done
done
for lang in c c++;do
 if [[ $lang == c ]];then compiler=cc;std=c11;else compiler=c++;std=c++17;fi
 for profile in gnu strict;do
  cfg=(-U_GNU_SOURCE);if [[ $profile == gnu ]];then cfg=(-D_GNU_SOURCE);fi
  opts=(-x "$lang" -std="$std" "${cfg[@]}" -nostdinc -Werror -Wall -Wextra -c tests/pipexfer/sdk.c)
  "$compiler" "${opts[@]}" -Iabi/musl/include -o "$d/sdk.o"
  "$compiler" "${opts[@]}" -I"$MUSL_PREFIX/include" -o "$d/ref.o"
  cmp "$d/sdk.o" "$d/ref.o"
 done
done
src=crates/velc-filexfer/src/standalone.rs
sed 's/\[fd_word(i),ip,fd_word(o),op,n,f as u64\]/[fd_word(i),op,fd_word(o),ip,n,f as u64]/' "$src" >"$d/mutation.rs"
! cmp -s "$src" "$d/mutation.rs"
opts=(--crate-name velc_filexfer --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings)
if verus --output-json --compile "${opts[@]}" -o "$d/mutation.o" "$d/mutation.rs" >"$d/mutation.json" 2>"$d/mutation.err";then exit 1;fi
[[ ! -f "$d/mutation.o" ]];grep -q 'postcondition not satisfied' "$d/mutation.err"
echo "PASS native $(cat "$d/velc-owned.out"); same-object static and owned PIE"
