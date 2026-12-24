#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}");cc="$MUSL_PREFIX/bin/musl-gcc";bash tools/get-lua.sh
ref=$(realpath "$VELC_REFS/lua-5.4.7");d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
src=(lapi lcode lctype ldebug ldo ldump lfunc lgc llex lmem lobject lopcodes lparser lstate lstring ltable ltm lundump lvm lzio lauxlib lbaselib lcorolib lstrlib lutf8lib ldblib loadlib ltablib liolib loslib)
objs=()
for x in "${src[@]}" embed;do a="$ref/$x.c";if [[ $x = embed ]];then a="$ROOT/tests/lua/embed.c";else objs+=("$d/$x.o");fi
 tools/velc-cc --velc-dynamic -std=gnu11 -D_GNU_SOURCE -DLUA_USE_POSIX -O2 -Werror=implicit-function-declaration -I"$ref" -MD -MF "$d/$x.d" -c "$a" -o "$d/$x.o"
done
python3 - "$d" "$ref" "$ROOT" <<'PY'
from pathlib import Path as P
import sys
d,ref,root=map(P,sys.argv[1:]);fs=list(d.glob('*.d'));assert len(fs)==31
for f in fs:
 v=f.read_text().replace('\\\n',' ').split(':',1)[1].split();assert v
 assert all(P(p).resolve()==root/'tests/lua/embed.c' or P(p).resolve().is_relative_to(ref) or P(p).resolve().is_relative_to(root/'abi/musl/include') for p in v)
PY
ar rcsD "$d/lua.a" "${objs[@]}";"$cc" -static -no-pie "$d/embed.o" "$d/lua.a" -lm -o "$d/musl"
ld -static -z noexecstack -Map="$d/map" -o "$d/velc" "$core/crt1.o" "$d/embed.o" "$d/lua.a" "$core/libvelc.a"
test -z "$(nm -u "$d/velc")";grep -Fq 'libvelc.a(allocator.o)' "$d/map"
"$cc" -pie "-Wl,--dynamic-linker,$d/provider" "$d/embed.o" "$d/lua.a" -lm -o "$d/pair"
test "$(readelf -dW "$d/pair"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p')" = libc.so
for a in musl velc;do so="$MUSL_SO";if [[ $a = velc ]];then so="$core/libc.so";fi;ln -sfn "$(realpath "$so")" "$d/provider"
 for mode in static dynamic;do p="$d/$a";if [[ $mode = dynamic ]];then p="$d/pair";fi
  for name in original patterns workload;do f="$ref/testes/goto.lua";if [[ $name = patterns ]];then f="$ref/testes/pm.lua";fi;if [[ $name = workload ]];then f="$ROOT/tests/lua/workload.lua";fi
   (cd "$d";timeout 55 env -i LC_ALL=C TZ=UTC0 LUA_PATH= LUA_CPATH= "$p" "$f")>"$d/$a.$mode.$name" 2>"$d/err"
   test ! -s "$d/err";cmp "$d/musl.static.$name" "$d/$a.$mode.$name"
  done
 done
done
grep -Fxq 'OK' "$d/musl.static.original";grep -Fxq 'OK' "$d/musl.static.patterns";grep -Fxq 'table io os native: 1024/524800 and private file round trip' "$d/musl.static.workload";grep -Fxq 'Lua 54 factorial 3628800 coroutine 338350 collections 10000' "$d/musl.static.workload"
python3 - "$d" "${2:-target/tests/lua.json}" <<'PY'
from pathlib import Path as P
from hashlib import sha256
import json,sys
d,out=map(P,sys.argv[1:]);out.parent.mkdir(parents=True,exist_ok=True);out.write_text(json.dumps({'commit':'1ab3208a1fceb12fca8f24ba57d6e13c5bff15e3','sdk_objects':30,'links':['reference_static','candidate_static','reference_same_pie','candidate_same_pie'],'native_static':True,'scripts':['upstream/testes/goto.lua','upstream/testes/pm.lua','native table/I/O/time with private test file','embedding VM/GC/coroutine/bytecode/UTF-8'],'objects':[[p.name,sha256(p.read_bytes()).hexdigest()] for p in sorted(d.glob('*.o')) if p.name!='embed.o'],'full_lua_cli':False},indent=2)+'\n')
PY
echo "PASS Lua 5.4.7: 30 unmodified production objects; original goto.lua/pm.lua, table/I/O/OS, embedded VM, GC, coroutine, bytecode and UTF-8 exact across static and same PIE"
