#!/bin/bash
set -euo pipefail;source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";r=$(realpath "${1:-target/velc}");cc="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
for ((i=2;i>=0;i--));do flags=();if ((i<2));then flags=(-DCHILD=$((i+1)) '-Wl,-rpath,$ORIGIN' -L"$d" -Wl,--no-as-needed,-l:libforest$((i+1)).so);fi
 "$cc" -std=c11 -O2 -fPIC -shared -DID=$i -Wl,-soname,libforest$i.so,-z,now tests/start-forest/node.c "${flags[@]}" -o "$d/libforest$i.so";done
"$cc" -std=c11 -O2 -fPIE -pie -Wl,--export-dynamic,-z,now,"--dynamic-linker,$d/owner" tests/start-forest/small-stack.c -o "$d/app"
for who in musl velc;do so="$MUSL_SO";[[ $who == musl ]]||so="$r/libc.so";ln -sfn "$so" "$d/owner";rc=0;timeout 15 env -i LC_ALL=C "$d/app" "$d/libforest0.so" >"$d/$who" 2>"$d/$who.err" || rc=$?;echo "$who 16 KiB status=$rc";[[ $rc = 0 && ! -s "$d/$who.err" ]];done
cmp "$d/musl" "$d/velc";grep -Fq '16 KiB worker opened' "$d/musl";echo 'PASS native runtime dlopen chain on exactly 16 KiB surrounded by inaccessible guard pages'
