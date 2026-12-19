#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
r=$(realpath "${1:-target/velc}");m="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
for f in smoke redirect;do "$m" -O2 -fPIE -Wall -Wextra -Werror -c "tests/pwiter/$f.c" -o "$d/$f.o";done
"$m" -static -no-pie -Wl,--wrap=fopen "$d/smoke.o" "$d/redirect.o" -o "$d/musl"
ld -static -z noexecstack --wrap=fopen -Map "$d/archive.map" "$r/crt1.o" "$d/smoke.o" "$d/redirect.o" "$r/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(accounts.o)' "$d/archive.map";[[ -z $(nm -u "$d/velc") ]]
! readelf -ldW "$r/libc.so"|grep -Eq 'NEEDED|INTERP'
"$m" -pie "-Wl,--dynamic-linker,$d/loader" "$d/smoke.o" -o "$d/owned"
[[ $(readelf -dW "$d/owned"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p') == libc.so ]]
before=$(sha256sum "$d/owned")
for i in musl velc;do
 so="$r/libc.so";if [[ $i == musl ]];then so="$MUSL_SO";fi
 ln -sfn "$(realpath "$so")" "$d/loader"
 for mode in default explicit owned;do
  exe="$d/$i";arg="$mode";if [[ $mode == owned ]];then exe="$d/owned";arg=explicit;fi
  w="$d/$i-$mode";mkdir "$w";rc=0
  (cd "$w"&&timeout --kill-after=2 12 env -i LC_ALL=C "$exe" "--$arg")>"$w/out"||rc=$?
  [[ $rc == 84 && $(sha256sum "$d/owned") == "$before" ]];cmp "$d/musl-$arg/out" "$w/out"
 done
done
for so in "$MUSL_SO" "$r/libc.so";do
 readelf --dyn-syms -W "$so"|awk '$8=="endpwent" && $5=="WEAK"{ep=$2;ok++} $8=="setpwent" && $5=="GLOBAL"{sp=$2;ok++} $8=="endgrent" && $5=="WEAK"{eg=$2;ok++} $8=="setgrent" && $5=="GLOBAL"{sg=$2;ok++} END{exit !(ok==4 && ep==sp && eg==sg)}'
done
echo 'PASS account iteration: both static modes and explicit-FILE owned PIE, fixture-only paths, exact weak aliases'
