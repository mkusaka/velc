#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
here="$ROOT/tests/cancel-public"
core=$(realpath "${1:-$ROOT/target/velc}")
musl="$MUSL_PREFIX"
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
export VELC_OUT="$core"
sdk="$ROOT/tools/velc-cc"
cd "$out"
opts=(-std=c11 -Wall -Wextra -Werror -O2)
bash "$sdk" --velc-dynamic "${opts[@]}" -c "$here/fixture.c" -o pair.o
bash "$sdk" --velc-dynamic "${opts[@]}" -DVELC_PRIVATE -c "$here/transport.c" -o private.o
bash "$sdk" --velc-dynamic "${opts[@]}" -c "$here/transport.c" -o public.o
"$musl/bin/musl-gcc" "${opts[@]}" -c "$here/transport.c" -o reference.o
"$musl/bin/musl-gcc" -static -no-pie pair.o reference.o -o ref
bash "$sdk" -Wl,-Map=own.map pair.o private.o -o own
bash "$sdk" -static-pie pair.o private.o -o pie
bash "$sdk" pair.o public.o -o request
bash "$sdk" --velc-dynamic pair.o public.o -o dyn
grep -F 'libvelc.a(thread.o)' own.map >/dev/null
test -z "$(nm -u own)" && test -z "$(nm -u pie)"
readelf -lW dyn | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
for k in ref own pie request dyn; do timeout --kill-after=1s 10s env -i LC_ALL=C "./$k" >"$k.out"; done
timeout --kill-after=1s 10s env -i LC_ALL=C "$musl/lib/libc.so" ./dyn >hosted.out
for k in own pie request dyn hosted; do cmp ref.out "$k.out"; done
test "$(wc -l <ref.out)" = 2

cat >supported.h <<'C'
#include <pthread.h>
int (*set_mode)(int,int *)=pthread_setcancelstate;
void (*checkpoint)(void)=pthread_testcancel;
int masks[(PTHREAD_CANCEL_ENABLE==0&&PTHREAD_CANCEL_DISABLE==1&&PTHREAD_CANCEL_MASKED==2)?1:-1];
void *sentinel=PTHREAD_CANCELED;
int (*request)(pthread_t)=pthread_cancel;
int (*set_type)(int,int *)=pthread_setcanceltype;
C
for language in c c++; do
    std=c11; cc=cc
    if [[ $language == c++ ]]; then std=c++17; cc=c++; fi
    VELC_CC=$cc bash "$sdk" -x "$language" -std="$std" -D_POSIX_C_SOURCE=200809L -Werror -fsyntax-only supported.h
done
ar p "$core/libvelc.a" thread.o >thread.o
for name in setcancelstate testcancel; do
    ar p "$musl/lib/libc.a" "pthread_$name.lo" >"ref-$name.o"
done
python3 - "$core/libc.so" "$musl/lib/libc.so" <<'PY'
import subprocess,sys
def table(file,flag):
    rows={}
    for l in subprocess.check_output(["readelf","-W",flag,file],text=True).splitlines():
        f=l.split()
        if len(f)>=8 and f[0].endswith(":") and f[6]!="UND":
            rows[f[7]]=f
    return rows
def key(row):
    return row[6],int(row[1],16)
for name in ("setcancelstate","testcancel"):
    public="pthread_"+name; partner="__"+public
    for f in ("thread.o","ref-"+name+".o"):
        rows=table(f,"-s")
        assert rows[public][3:6]==["FUNC","WEAK","DEFAULT"], (f,rows[public])
        assert rows[partner][3:6]==["FUNC","GLOBAL","HIDDEN"], (f,rows[partner])
        assert key(rows[public])==key(rows[partner]),(f,name)
    for f in sys.argv[1:]:
        dyn=table(f,"--dyn-syms")
        assert dyn[public][3:6]==["FUNC","WEAK","DEFAULT"] and partner not in dyn,(f,name)
        full=table(f,"-s")
        assert full[partner][3:6]==["FUNC","LOCAL","DEFAULT"],(f,full[partner])
        assert key(full[partner])==key(dyn[public]),(f,name)
own,ref=(table(f,"--dyn-syms") for f in sys.argv[1:])
for name in ("pthread_cancel","pthread_setcanceltype"):
    assert own[name][3:6]==ref[name][3:6],name
assert not any(x.startswith("__velc_cancel_") for x in own)
PY
cat ref.out
echo 'PASS cancellation state, checkpoint and request: hidden ticket and public call, static and dynamic'
