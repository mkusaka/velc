#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}");cc="$MUSL_PREFIX/bin/musl-gcc";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
mkdir "$d/other"
"$cc" -std=c11 -O2 -fPIC -shared -Wl,--hash-style=gnu,-soname,libleaf.so,-z,now,-z,relro tests/start-needed/leaf.c -o "$d/libleaf.so"
"$cc" -std=c11 -O2 -fPIC -pie -Wl,--export-dynamic,-z,now,-z,relro,"--dynamic-linker,$d/provider" '-Wl,-rpath,$ORIGIN' tests/start-needed/main.c -L"$d" -Wl,--no-as-needed,-l:libleaf.so -o "$d/app"
test "$(readelf -dW "$d/app"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p'|xargs)" = 'libleaf.so libc.so'
for owner in musl velc;do so="$MUSL_SO";[[ $owner = musl ]]||so="$core/libc.so";ln -sfn "$(realpath "$so")" "$d/provider"
 (cd "$d/other";timeout 8 env -i LC_ALL=C "$d/app" "$d/libleaf.so") >"$d/$owner.out" 2>"$d/$owner.err"
 test "$(cat "$d/$owner.out")" = lamAL;test ! -s "$d/$owner.err"
done
mv "$d/libleaf.so" "$d/other/libleaf.so"
for owner in musl velc;do so="$MUSL_SO";[[ $owner = musl ]]||so="$core/libc.so";ln -sfn "$(realpath "$so")" "$d/provider"
 set +e;(cd "$d/other";timeout 8 env -i LC_ALL=C "$d/app" ./libleaf.so) >"$d/$owner.out" 2>"$d/$owner.err";s=$?;set -e
 test "$s" -eq 127;test ! -s "$d/$owner.out"
done
grep -q 'Error loading shared library libleaf.so' "$d/musl.err";cmp "$d/musl.err" "$d/velc.err"
echo 'PASS startup sibling: exact main and leaf ownership/constructor order, current-directory independence and missing-DSO rejection'
