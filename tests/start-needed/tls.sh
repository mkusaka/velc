#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";core=$(realpath "${1:-target/velc}")
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT;mkdir "$d/away"
cc="$MUSL_PREFIX/bin/musl-gcc"
"$cc" -O2 -Wall -Wextra -Werror -fPIC -shared -Wl,-soname,libtstate.so,-z,now,-z,relro tests/start-needed/tls-leaf.c -o "$d/libtstate.so"
readelf -lW "$d/libtstate.so" |grep -F ' TLS ';readelf -Wr "$d/libtstate.so"|grep -F 'R_X86_64_DTPMOD64'
readelf -Wr "$d/libtstate.so"|grep -E 'R_X86_64_64 .*startup_leaf_anchor'
for cfg in both leaf;do opts=();[[ $cfg = both ]]||opts=(-DLEAF_ONLY)
 "$cc" -O2 -Wall -Wextra -Werror -fPIC -pie "${opts[@]}" -Wl,--export-dynamic,-z,now,-z,relro,"--dynamic-linker,$d/chosen" '-Wl,-rpath,$ORIGIN' tests/start-needed/tls-main.c -L"$d" -Wl,--no-as-needed,-l:libtstate.so -o "$d/$cfg"
 test "$(readelf -dW "$d/$cfg"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p'|xargs)" = 'libtstate.so libc.so'
 if [[ $cfg = both ]];then
  readelf -lW "$d/$cfg"|grep -F ' TLS ';readelf -Wr "$d/$cfg"|grep -E 'R_X86_64_TPOFF64.*tls_main';readelf -Wr "$d/$cfg"|grep -E 'R_X86_64_64 .*startup_leaf_anchor'
 else if readelf -lW "$d/$cfg"|grep -Fq ' TLS ';then exit 1;fi;fi
 digest=$(sha256sum "$d/$cfg" "$d/libtstate.so")
 for owner in musl velc;do so="$MUSL_SO";[[ $owner = musl ]]||so="$core/libc.so";ln -sfn "$(realpath "$so")" "$d/chosen"
 (cd "$d/away";timeout 10 env -i LC_ALL=C "$d/$cfg" "$d/libtstate.so") >"$d/$cfg-$owner.out" 2>"$d/$cfg-$owner.err"
 test "$(cat "$d/$cfg-$owner.out")" = LMT; test ! -s "$d/$cfg-$owner.err";done
 test "$digest" = "$(sha256sum "$d/$cfg" "$d/libtstate.so")"
done
# Unique strong public startup TLS is now admitted. A valid weak public
# definition is still outside the bounded binding profile. The pinned loader
# runs both DSOs; the candidate must admit strong and reject weak pre-init.
for binding in strong weak;do
 attr="";elf=GLOBAL
 if [[ "$binding" = weak ]];then attr="__attribute__((weak))";elf=WEAK;fi
 cat "$ROOT/tests/start-needed/tls-leaf.c" >"$d/public.c"
 printf '__thread %s int publicly_preemptible=10;\n' "$attr" >>"$d/public.c"
 "$cc" -O2 -fPIC -shared -Wl,-soname,libtstate.so,-z,now,-z,relro "$d/public.c" -o "$d/libtstate.so"
 readelf --dyn-syms -W "$d/libtstate.so"|grep -E "TLS +$elf +DEFAULT .*publicly_preemptible"
 digest=$(sha256sum "$d/leaf" "$d/libtstate.so")
 for owner in musl velc;do
  so="$MUSL_SO";[[ $owner != velc ]]||so="$core/libc.so";ln -sfn "$(realpath "$so")" "$d/chosen"
  rc=0;(cd "$d/away";timeout 10 env -i "$d/leaf" "$d/libtstate.so") >"$d/public.out" 2>"$d/public.err" || rc=$?
  test ! -s "$d/public.err"
  if [[ $owner = velc && $binding = weak ]];then test "$rc" = 127;test ! -s "$d/public.out"
  else test "$rc" = 0;test "$(cat "$d/public.out")" = LMT;fi
 done
 test "$digest" = "$(sha256sum "$d/leaf" "$d/libtstate.so")"
done
echo 'PASS startup sibling TLS policy: unique strong accepted by both, weak accepted only by reference and cleanly refused before initialization'
echo 'PASS startup TLS: same PIE initialized executable TLS with relocated file pointers, local-dynamic sibling modules in both numbering layouts, six independent thread records'
