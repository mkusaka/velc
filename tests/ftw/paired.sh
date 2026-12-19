#!/usr/bin/env bash
# All paths are within newly created private fixtures. Limits apply only to the child.
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}");cc="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
for item in xattr:65 ftw:66 depth:68 readdir-fault:69;do
 suite=${item%:*};want=${item#*:};src=tests/ftw/$suite.c;case $suite in ftw|xattr)src="tests/$suite/smoke.c";;esac
 "$cc" -std=c11 -fPIE -O2 -Wall -Wextra -Werror -c "$src" -o "$d/s.o"
 args=();if [[ $suite = readdir-fault ]];then args+=(-Wl,--wrap=readdir);fi
 "$cc" -static -no-pie "${args[@]}" "$d/s.o" -o "$d/musl"
 args=();if [[ $suite = readdir-fault ]];then args+=(--wrap=readdir);fi
 ld -static -z noexecstack -o "$d/velc" "$core/crt1.o" "${args[@]}" "$d/s.o" "$core/libvelc.a"
 test -z "$(nm -u "$d/velc")"
 "$cc" -pie "-Wl,--dynamic-linker,$d/provider" "$d/s.o" -o "$d/pair"
 test "$(readelf -dW "$d/pair"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p')" = libc.so
 for a in musl velc;do so="$MUSL_SO";if [[ $a = velc ]];then so="$core/libc.so";fi;ln -sfn "$(realpath "$so")" "$d/provider"
  for link in static dynamic;do
   if [[ $suite = readdir-fault && $link = dynamic ]];then continue;fi
   p="$d/$a";if [[ $link = dynamic ]];then p="$d/pair";fi
   work="$d/$suite-$a-$link";mkdir "$work";rc=0;(cd "$work";timeout 20 env -i LC_ALL=C "$p") >"$work/out" 2>&1 || rc=$?
   if [[ $rc != "$want" ]];then cat "$work/out";echo "$suite $a $link: $rc expected $want" >&2;exit 1;fi
   cmp "$d/$suite-musl-static/out" "$work/out"
  done
 done
done
echo "PASS owned filesystem: native xattr and ftw/nftw same-object static and owned PIE, 65-deep private limit and static readdir fault"
