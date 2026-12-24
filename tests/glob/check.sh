#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}");cc=$MUSL_PREFIX/bin/musl-gcc;d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
python3 tests/glob/fixture.py "$d/tree"
flags=(-std=c11 -O2 -Wall -Wextra -Werror -fPIE -fno-builtin)
"$cc" "${flags[@]}" -c tests/glob/smoke.c -o "$d/in.o"
"$cc" -static -no-pie "$d/in.o" -o "$d/musl"
ld -static -z noexecstack -Map="$d/link.map" "$core/crt1.o" "$d/in.o" "$core/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(glob.o)' "$d/link.map";test -z "$(nm -u "$d/velc")"
for i in musl velc;do (cd "$d/tree"; env -i LC_ALL=C PATH=/usr/bin:/bin "../$i") >"$d/$i.out";done
cmp "$d/musl.out" "$d/velc.out";test "$(wc -l <"$d/musl.out")" = 1718
"$cc" "${flags[@]}" -DVELC_SMALL_STACK -c tests/glob/smoke.c -o "$d/short.o"
ld -static -z noexecstack "$core/crt1.o" "$d/short.o" "$core/libvelc.a" -o "$d/short"
(cd "$d/tree";env -i LC_ALL=C ../short) >"$d/short.out";cmp "$d/musl.out" "$d/short.out"
"$cc" "${flags[@]}" -c tests/glob/fault.c -o "$d/fault.o"
wrap=(--wrap=malloc --wrap=calloc --wrap=realloc --wrap=free --wrap=getpwuid_r --wrap=getpwnam_r)
ld -static -z noexecstack "${wrap[@]}" "$core/crt1.o" "$d/fault.o" "$core/libvelc.a" -o "$d/fault"
(cd "$d/tree";env -i LC_ALL=C ../fault)
"$cc" -pie "-Wl,--dynamic-linker,$d/provider" "$d/in.o" -o "$d/pair"
test "$(readelf -dW "$d/pair"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p')" = libc.so
for i in musl velc;do so="$MUSL_SO";if [[ $i = velc ]];then so="$core/libc.so";fi
 ln -sfn "$(realpath "$so")" "$d/provider";(cd "$d/tree";env -i LC_ALL=C PATH=/usr/bin:/bin ../pair) >"$d/$i.dyn";cmp "$d/musl.out" "$d/$i.dyn";done
echo "PASS glob: 1718 generated/directed native outcomes exact, directory sorting, symlinks, callbacks, account fixtures, cleanup and guarded 16 KiB stack"
