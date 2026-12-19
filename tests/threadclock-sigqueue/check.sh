#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
r=$(realpath "${1:-target/velc}");m="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
"$m" -O2 -fPIE -Wall -Wextra -Werror -c tests/threadclock-sigqueue/smoke.c -o "$d/app.o"
"$m" -static -no-pie "$d/app.o" -o "$d/musl"
ld -static -z noexecstack -Map "$d/map" "$r/crt1.o" "$d/app.o" "$r/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(sigmask.o)' "$d/map"
grep -Fq 'libvelc.a(thread_meta.o)' "$d/map"
[[ -z $(nm -u "$d/velc") ]]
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
  [[ $rc == 105 && $(sha256sum "$d/owned") == "$before" ]]
  cmp "$d/musl-static.out" "$d/$owner-$form.out"
 done
done
for lib in "$MUSL_SO" "$r/libc.so";do
 [[ $(readelf --dyn-syms -W "$lib"|awk '$4=="FUNC" && $5=="GLOBAL" && $6=="DEFAULT" && $7!="UND" && ($8=="sigqueue" || $8=="pthread_getcpuclockid"){print $8}'|sort|xargs) == 'pthread_getcpuclockid sigqueue' ]]
done
for lang in c c++;do
 if [[ $lang == c ]];then compiler=cc;std=c11;else compiler=c++;std=c++17;fi
 opts=(-x "$lang" -std="$std" -U_GNU_SOURCE -D_POSIX_C_SOURCE=200809L -nostdinc -Werror -Wall -Wextra -c tests/threadclock-sigqueue/sdk.c)
 "$compiler" "${opts[@]}" -Iabi/musl/include -o "$d/sdk.o"
 "$compiler" "${opts[@]}" -I"$MUSL_PREFIX/include" -o "$d/ref.o"
 cmp "$d/sdk.o" "$d/ref.o"
done
source "$ROOT/verification/stage_sources.sh"
for unit in sigmask thread_meta;do
 work=$(stage_verifier_sources "$d/closure-$unit" "$unit")
 src="crates/velc-$unit/src/standalone.rs"
 if [[ $unit == sigmask ]];then
  sed 's/QueueHead{signo:signal,errno:0,action:-1,/QueueHead{signo:signal,errno:0,action:0,/' "$src" >"$work/standalone.rs"
 else
  sed 's/let x=(-1i64-tid as i64)\*8+6;/let x=(-1i64-tid as i64)*8+2;/' "$src" >"$work/standalone.rs"
 fi
 ! cmp -s "$src" "$work/standalone.rs"
 if verus --output-json --compile --crate-name "velc_$unit" --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings -o "$d/mutation.o" "$work/standalone.rs" >"$d/mutation.json" 2>"$d/mutation.err";then exit 1;fi
 [[ ! -f "$d/mutation.o" ]];grep -q 'postcondition not satisfied' "$d/mutation.err"
done
echo "PASS $(cat "$d/velc-pie.out"); static and owned PIE"
