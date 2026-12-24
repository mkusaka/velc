#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
ref=$(realpath "$VELC_REFS/zlib-1.3.1");core=$(realpath "${1:-target/velc}");cc="$MUSL_PREFIX/bin/musl-gcc"
bash tools/get-zlib.sh
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
mkdir -p "$d/obj"; objs=()
for src in adler32 crc32 deflate infback inffast inflate inftrees trees zutil compress uncompr gzclose gzlib gzread gzwrite test/example test/minigzip;do
 n=${src##*/};tools/velc-cc --velc-dynamic -O2 -D_GNU_SOURCE -D_LARGEFILE64_SOURCE=1 -DHAVE_UNISTD_H=1 -I"$ref" -MD -MF "$d/obj/$n.d" -c "$ref/$src.c" -o "$d/obj/$n.o"
 [[ $src = test/* ]] || objs+=("$d/obj/$n.o")
done
python3 - "$d/obj" "$ref" "$ROOT/abi/musl/include" <<'PY'
import sys
from pathlib import Path as P
o,r,s=map(P,sys.argv[1:]); files=list(o.glob('*.d'));assert len(files)==17
for f in files:
 vals=f.read_text().replace('\\\n',' ').split(':',1)[1].split();assert vals
 assert all(any(P(p).resolve().is_relative_to(t) for t in (r,s)) for p in vals),(f,vals)
PY
ar rcsD "$d/libz.a" "${objs[@]}"
for a in example minigzip;do
 in=("$d/obj/$a.o" "$d/libz.a")
 "$cc" -static -no-pie "${in[@]}" -o "$d/musl-$a"
 ld -static -z noexecstack -Map="$d/$a.map" -o "$d/velc-$a" "$core/crt1.o" "${in[@]}" "$core/libvelc.a"
 grep -Fq 'libvelc.a(stdio.o)' "$d/$a.map";test -z "$(nm -u "$d/velc-$a")"
 if readelf -lW "$d/velc-$a" |grep -q INTERP;then exit 1;fi
 "$cc" -pie "-Wl,--dynamic-linker,$d/provider" "${in[@]}" -o "$d/pair-$a"
 test "$(readelf -dW "$d/pair-$a"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p')" = libc.so
done
ld -shared -soname libz.so.1 --hash-style=gnu -z now -z relro -z noexecstack -z text -o "$d/libz.so.1" "${objs[@]}" -L"$core" -l:libc.so
test "$(readelf -dW "$d/libz.so.1"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p')" = libc.so
for a in example minigzip;do
 "$cc" -pie -Wl,-z,now,-z,relro,"--dynamic-linker,$d/provider" '-Wl,-rpath,$ORIGIN' "$d/obj/$a.o" -L"$d" -Wl,--no-as-needed,-l:libz.so.1 -o "$d/start-$a"
 test "$(readelf -dW "$d/start-$a"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p'|xargs)" = 'libz.so.1 libc.so'
done
"$cc" -fPIE -O2 -pie "-Wl,--dynamic-linker,$d/provider" tests/zlib/plugin.c -o "$d/plugin"
# Ordinary linked startup, not dlopen: these fifteen original zlib objects
# reside behind another DSO that imports and exercises their stream API.
"$cc" -std=c11 -O2 -fPIC -I"$ref" -shared -Wl,-soname,libzrelay.so,-z,now,-z,relro '-Wl,-rpath,$ORIGIN' tests/zlib/relay.c -L"$d" -Wl,--no-as-needed,-l:libz.so.1 -o "$d/libzrelay.so"
"$cc" -std=c11 -O2 -fPIC -pie -Wl,-z,now,-z,relro,"--dynamic-linker,$d/provider" '-Wl,-rpath,$ORIGIN' -Wl,-rpath-link,"$d" tests/zlib/relay-main.c -L"$d" -Wl,--no-as-needed,-l:libzrelay.so -o "$d/relay-main"
test "$(readelf -dW "$d/libzrelay.so"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p'|xargs)" = 'libz.so.1 libc.so'
test "$(readelf -dW "$d/relay-main"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p'|xargs)" = 'libzrelay.so libc.so'
mkdir "$d/relay-away"
for owner in "$MUSL_SO" "$core/libc.so";do
 ln -sfn "$(realpath "$owner")" "$d/provider"
 (cd "$d/relay-away";env -i LC_ALL=C "$d/relay-main" "$d/libzrelay.so" "$d/libz.so.1") >"$d/result" 2>"$d/error"
 test "$(cat "$d/result")" = 'native indirect zlib: 49152 byte round trip';test ! -s "$d/error"
done
echo 'PASS zlib startup relay: 15 unchanged core objects, two actual sibling DSOs and exact device/inode ownership of both levels'
python3 tests/zlib/compare.py "$d" "$(realpath "$MUSL_SO")" "$core/libc.so" "${2:-target/tests/zlib.json}"
