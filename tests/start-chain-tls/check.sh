#!/usr/bin/env bash
set -euo pipefail;source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";core=$(realpath "${1:-target/velc}"); cc="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT;mkdir "$d/other"
for ((i=2;i>=0;i--));do flags=();if ((i<2));then flags=(-Wl,-rpath,'$ORIGIN' -L"$d" -Wl,--no-as-needed,-l:libmt$((i+1)).so);fi
 "$cc" -std=c11 -O2 -fPIC -shared -DID=$i -DCHILD=$((i+1)) tests/start-chain-tls/node.c -Wl,-soname,libmt$i.so,-z,now,-z,relro "${flags[@]}" -o "$d/libmt$i.so"
 if ((i!=1));then readelf -rW "$d/libmt$i.so"|grep -q 'R_X86_64_DTPMOD64';readelf -lW "$d/libmt$i.so"|grep -q ' TLS ';fi
done
for main in no yes;do flags=();if [[ $main == yes ]];then flags=(-DMAIN_TLS);fi
 "$cc" -std=c11 -O2 -fPIE -pie "${flags[@]}" tests/start-chain-tls/app.c -Wl,--export-dynamic,-z,now,-z,relro,"--dynamic-linker,$d/owner" '-Wl,-rpath,$ORIGIN' -Wl,-rpath-link,"$d" -L"$d" -Wl,--no-as-needed,-l:libmt0.so -o "$d/app"
 if [[ $main == yes ]];then readelf -lW "$d/app"|grep -q ' TLS ';else if readelf -lW "$d/app"|grep -q ' TLS ';then exit 1;fi;fi
 before=$(sha256sum "$d/app")
 for owner in musl velc;do lib="$MUSL_SO";[[ $owner == musl ]]||lib="$core/libc.so";ln -sfn "$(realpath "$lib")" "$d/owner"
 (cd "$d/other";timeout 14 env -i LC_ALL=C "$d/app") >"$d/$owner.out" 2>"$d/$owner.err" || { rc=$?;printf '%s TLS=%s rc=%s\n' "$owner" "$main" "$rc" >&2;exit "$rc"; }
 test ! -s "$d/$owner.err";done
 cmp "$d/musl.out" "$d/velc.out";grep -qx 'three libraries; two private GD modules; main plus six threads' "$d/musl.out";test "$before" = "$(sha256sum "$d/app")"
done
# A legitimate weak TLS symbol in the leaf is outside the admitted model.
# The reference is allowed to resolve it; the owned profile must refuse prior
# to any application activity, rather than treating it as private.
"$cc" -std=c11 -O2 -fPIC -shared -DID=2 -DCHILD=3 -DWEAK_FIXTURE tests/start-chain-tls/node.c -Wl,-soname,libmt2.so,-z,now,-z,relro -o "$d/libmt2.so"
readelf --dyn-syms -W "$d/libmt2.so" |grep -Eq 'TLS +WEAK +DEFAULT +[0-9]+ +initialized$'
ln -sfn "$(realpath "$MUSL_SO")" "$d/owner";(cd "$d/other";timeout 14 env -i LC_ALL=C "$d/app") >"$d/ref-scope" 2>"$d/ref-err"
test ! -s "$d/ref-err";cmp "$d/musl.out" "$d/ref-scope"
ln -sfn "$(realpath "$core/libc.so")" "$d/owner";rc=0;(cd "$d/other";timeout 14 env -i LC_ALL=C "$d/app") >"$d/actual-scope" 2>"$d/actual-err"||rc=$?
test "$rc" = 127;test ! -s "$d/actual-scope";test ! -s "$d/actual-err"
echo 'PASS startup private TLS: three genuine DSOs, forward IDs with/without main TLS, pointer relocations, 64/256 alignment, zero-fill, seven simultaneously live private copies'
