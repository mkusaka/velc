#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
r=$(realpath "${1:-target/velc}");m="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
"$m" -O2 -fPIE -Wall -Wextra -Werror -c tests/protocol/smoke.c -o "$d/app.o"
"$m" -static -no-pie "$d/app.o" -o "$d/musl"
ld -static -z noexecstack -Map "$d/map" "$r/crt1.o" "$d/app.o" "$r/libvelc.a" -o "$d/velc"
! readelf -ldW "$d/velc"|grep -Eq 'NEEDED|INTERP'
grep -Fq 'libvelc.a(velc_c-getproto' "$d/map"
undefined=$(nm -u "$d/velc")
[[ -z $undefined ]]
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
# Keep exactly the sections reached from the five entries in the two crates.
roots=()
for name in $expected; do roots+=(-u "$name"); done
ld -r --gc-sections "${roots[@]}" "$r/velc_c.o" "$r/velc_net.o" -o "$d/member.o"
# Cross-crate Rust symbols are global in the objects, not C exports.
objcopy -w -L '_R*' "$d/member.o"
[[ $(readelf -sW "$d/member.o"|awk '$5=="GLOBAL" && $6=="DEFAULT" && $7!="UND"{print $8}'|sort|xargs) == "$expected" ]]
# ld -r keeps undefined symbols from discarded sections. Check every live relocation instead.
nm -u -P "$d/member.o" >"$d/undefined"
readelf -rW "$d/member.o" >"$d/relocs"
missing=$(awk 'NR==FNR {undef[$1]=1; next} $5 in undef {print $5}' "$d/undefined" "$d/relocs" | sort -u)
if [[ $missing != strlen ]]; then
    python3 tests/partial.py "$r" --relocations <<<"$missing"
    exit 1
fi
for lang in c c++;do
 if [[ $lang == c ]];then compiler=cc;std=c11;else compiler=c++;std=c++17;fi
 for feature in -D_GNU_SOURCE -U_GNU_SOURCE;do
  "$compiler" -x "$lang" -std="$std" "$feature" -D_POSIX_C_SOURCE=200809L -nostdinc -Werror -Wall -Wextra -c tests/protocol/sdk.c -Iabi/musl/include -o "$d/sdk.o"
  "$compiler" -x "$lang" -std="$std" "$feature" -D_POSIX_C_SOURCE=200809L -nostdinc -Werror -Wall -Wextra -c tests/protocol/sdk.c -I"$MUSL_PREFIX/include" -o "$d/ref.o"
  cmp "$d/sdk.o" "$d/ref.o"
 done
done
echo "PASS $(cat "$d/velc-owned.out"); same-object static and owned PIE"
