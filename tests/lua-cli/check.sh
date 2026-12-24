#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
core=$(realpath "${1:-target/velc}");cc="$MUSL_PREFIX/bin/musl-gcc";bash tools/get-lua.sh
ref=$(realpath "$VELC_REFS/lua-5.4.7");d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
(cd "$ref";sha256sum -c "$ROOT/tests/lua-cli/upstream.sha256")
mkdir -p "$d/objects";src=(lapi lcode lctype ldebug ldo ldump lfunc lgc llex lmem lobject lopcodes lparser lstate lstring ltable ltm lundump lvm lzio lauxlib lbaselib lcorolib lstrlib lutf8lib ldblib loadlib ltablib liolib loslib lmathlib linit lua)
test "${#src[@]}" -eq 33
for x in "${src[@]}";do tools/velc-cc --velc-dynamic -std=gnu11 -D_GNU_SOURCE -DLUA_USE_POSIX -DLUA_USE_DLOPEN -O2 -Werror=implicit-function-declaration -I"$ref" -MD -MF "$d/objects/$x.d" -c "$ref/$x.c" -o "$d/objects/$x.o";done
python3 - "$d/objects" "$ref" "$ROOT/abi/musl/include" <<'CHECK'
from pathlib import Path as P
import sys
d,r,s=map(P,sys.argv[1:]);files=list(d.glob('*.d'));assert len(files)==33
for f in files:
 v=f.read_text().replace('\\\n',' ').split(':',1)[1].split();assert v and all(any(P(n).resolve().is_relative_to(q) for q in (r,s)) for n in v)
CHECK
"$cc" -static -no-pie "$d/objects/"*.o -lm -ldl -o "$d/musl"
ld -static -z noexecstack -Map="$d/app.map" -o "$d/velc" "$core/crt1.o" "$d/objects/"*.o "$core/libvelc.a"
test -z "$(nm -u "$d/velc")";if readelf -lW "$d/velc"|grep -q INTERP;then exit 1;fi
grep -Fq 'libvelc.a(allocator.o)' "$d/app.map";grep -Fq 'libvelc.a(cpuclock.o)' "$d/app.map"
"$cc" -pie -Wl,--export-dynamic,"--dynamic-linker,$d/provider" "$d/objects/"*.o -lm -ldl -o "$d/pair"
test "$(readelf -dW "$d/pair"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p')" = libc.so
tools/velc-cc --velc-dynamic -std=c11 -fPIC -O2 -I"$ref" -c tests/lua-cli/module.c -o "$d/module.o"
ld -shared --hash-style=gnu -soname module.so -z now -z relro -z noexecstack -o "$d/module.so" "$d/module.o"
test "$(nm -D --undefined-only "$d/module.so" |awk '{print $2}')" = lua_pushinteger
python3 tests/lua-cli/run.py "$d" "$ref" "$MUSL_SO" "$core/libc.so" "${2:-target/tests/lua-cli.json}"

python3 tests/lua-cli/stock.py "$d" "$ref" "$MUSL_SO" "$core/libc.so" "${2:-target/tests/lua-cli.json}.stock.json"
