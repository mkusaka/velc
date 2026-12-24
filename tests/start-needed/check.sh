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
set +e;(cd "$d/other";timeout 8 env -i LC_ALL=C "$d/app" ./libleaf.so) >"$d/missing.out" 2>"$d/missing.err";s=$?;set -e
test "$s" -eq 127;test ! -s "$d/missing.out";test ! -s "$d/missing.err"
echo 'PASS startup sibling: exact main and leaf ownership/constructor order, current-directory independence and missing-DSO rejection'
source verification/stage_sources.sh
for kind in binding path lifecycle-tag lifecycle-shape;do
 src=$(stage_verifier_sources "$d/$kind" loader)
 if [[ $kind = binding ]];then f=binding;sed -i 's/if a!=0 \&\& b!=0 {None}/if a!=0 \&\& b!=0 {Some(a)}/' "$src/$f.rs"
 elif [[ $kind = lifecycle-tag ]];then f=binding;sed -i 's/owned_lookup==own \&\& leaf_value==Some(leaf)$/owned_lookup==own \&\& leaf_value.is_some()/' "$src/$f.rs"
 elif [[ $kind = lifecycle-shape ]];then f=binding;sed -i 's/info==(if weak {34}else{18}) \&\& other==0 \&\& 0<ndx \&\& ndx<0xff00/info==(if weak {34}else{18}) \&\& 0<ndx \&\& ndx<0xff00/' "$src/$f.rs"
 else f=plugins;sed -i 's/bytes\[n\]!=0 {return false;}/bytes[n]==0 {return false;}/' "$src/$f.rs";fi
 if cmp -s "$src/$f.rs" "crates/velc-loader/src/$f.rs";then exit 1;fi
 if verus --compile --crate-name velc_loader --crate-type lib --edition 2024 -Cpanic=abort --emit obj -o "$d/$kind.o" "$src/standalone.rs" >"$d/$kind.log" 2>&1;then exit 1;fi
 test ! -e "$d/$kind.o";grep -Fq 'postcondition not satisfied' "$d/$kind.log"
done
echo 'PASS initial dependency proof mutations rejected before object'
