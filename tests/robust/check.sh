#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";core=$(realpath "${1:-target/velc}")
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cc="$MUSL_PREFIX/bin/musl-gcc";ref=$(realpath "$MUSL_SO")
if readelf -ldW "$core/libc.so"|grep -Eq 'NEEDED|INTERP';then exit 1;fi
require_func(){ readelf -Ws "$1"|awk '$4=="FUNC" && $5=="GLOBAL" && $6=="DEFAULT" && $7!="UND" && $8=="pthread_mutex_consistent" {ok=1} END{exit !ok}';}
require_func "$ref";require_func "$core/libc.so"
VELC_OUT="$core" bash tools/velc-cc --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -c tests/robust/fixture.c -o "$d/app.o"
"$cc" -static -no-pie "$d/app.o" -o "$d/musl"
ld -static -z noexecstack -Map="$d/owner.map" "$core/crt1.o" "$d/app.o" "$core/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(wait.o)' "$d/owner.map";test -z "$(nm -u "$d/velc")"
"$cc" -pie "-Wl,--dynamic-linker,$d/provider" "$d/app.o" -o "$d/pie"
test "$(readelf -dW "$d/pie"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p')" = libc.so
readelf -lW "$d/pie"|grep -Fq "Requesting program interpreter: $d/provider"
hs=$(sha256sum "$d/pie")
for v in musl velc;do so="$ref";[[ "$v" == musl ]]||so="$core/libc.so"
 ln -sfn "$so" "$d/provider";test "$(realpath "$d/provider")" = "$so"
 for p in "$v" pie;do for w in musl velc;do
  timeout -k 2 15 env -i LC_ALL=C "$d/$p" "$d/$w" > "$d/$v-$p-$w.out";cmp "$d/musl-musl-musl.out" "$d/$v-$p-$w.out"
 done
 if [[ "$v" = velc ]];then timeout -k 2 15 env -i LC_ALL=C "$d/$p" --fork-reset;fi
 timeout -k 2 15 env -i LC_ALL=C "$d/$p" --deny-registration
 done
done
test "$(sha256sum "$d/pie")" = "$hs"
echo 'PASS robust mutexes: eight mixed-owner process-death runs, real Linux recovery, joined/detached exits and candidate child list reset'
