#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(cd -- "$here/../.." && pwd)
core=$(realpath "${1:?velc artifacts}")
musl=$(realpath "${2:?pinned musl prefix}")
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
export VELC_OUT="$core"
sdk="$root/tools/velc-cc"
cd "$out"
bash "$sdk" --velc-dynamic -std=c11 -Wall -Wextra -Werror -O2 -c "$here/fixture.c" -o pair.o
"$musl/bin/musl-gcc" -static -no-pie pair.o -o ref
bash "$sdk" -Wl,-Map=own.map pair.o -o own
bash "$sdk" --velc-dynamic pair.o -o dyn
grep -F 'libvelc.a(stdio.o)' own.map >/dev/null
test -z "$(nm -u own)"
readelf -lW dyn | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
for k in ref own dyn; do timeout 8 env -i LC_ALL=C "./$k" >"$k.out"; done
timeout 8 env -i LC_ALL=C "$musl/lib/libc.so" ./dyn >hosted.out
for k in own dyn hosted; do cmp ref.out "$k.out"; done
test "$(cat ref.out)" = "native distinct seek/tell ABI and shared stream-state effects passed"
bash "$sdk" --velc-dynamic -DPRIVATE_SEEK -std=c11 -Wall -Wextra -Werror -O2 -c "$here/fixture.c" -o private.o
"$musl/bin/musl-gcc" -static -no-pie private.o -o private-ref
bash "$sdk" private.o -o private-own
bash "$sdk" -static-pie private.o -o private-pie
for k in private-ref private-own private-pie; do
    test -z "$(nm -u "$k")"
    timeout 8 env -i LC_ALL=C "./$k" >"$k.out"
    cmp ref.out "$k.out"
done
for name in fseek ftell; do ar p "$musl/lib/libc.a" "$name.lo" >"$name.lo"; done
ar p "$core/libvelc.a" stdio.o >stdio.o
python3 - "$core/libc.so" "$musl/lib/libc.so" <<'PY'
import subprocess, sys
for i,file in enumerate(("stdio.o","fseek.lo","ftell.lo",*sys.argv[1:])):
    result={}
    for line in subprocess.check_output(["readelf","-W","-s" if i<3 else "--dyn-syms",file],text=True).splitlines():
        f=line.split()
        if len(f)>=8 and f[0].endswith(":") and f[6]!="UND":
            result[f[7]]=f
    def key(f):
        return f[6],int(f[1],16)
    for name in ("fseek","ftell"):
        if i in (1,2) and name not in result: continue
        primary=result[name]; extended=result[name+"o"]
        assert primary[3:6]==["FUNC","GLOBAL","DEFAULT"], (file,primary)
        assert extended[3:6]==["FUNC","WEAK","DEFAULT"], (file,extended)
        assert key(primary)!=key(extended), (file,name)
        internal="__"+name+"o"
        unlocked=internal+"_unlocked"
        if i<3:
            row=result[internal]
            assert row[3:6]==["FUNC","GLOBAL","HIDDEN"] and key(row)==key(extended), (file,row)
            raw=result[unlocked]
            assert raw[3:6]==["FUNC","GLOBAL","HIDDEN"] and key(raw)!=key(extended), (file,raw)
        else:
            assert internal not in result and unlocked not in result, (file,internal)
PY
echo 'PASS distinct native seek/tell families: weak LP64 off_t names, one locked implementation, sparse offset and buffered/pipe behavior'
