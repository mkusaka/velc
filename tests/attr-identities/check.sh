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
bash "$sdk" --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -c "$here/fixture.c" -o pair.o
"$musl/bin/musl-gcc" -static -no-pie pair.o -o ref
bash "$sdk" -Wl,-Map=own.map pair.o -o own
bash "$sdk" --velc-dynamic pair.o -o dyn
for m in velc_c-pthread_rwlock_destroy.o wait-; do grep -F "libvelc.a($m" own.map >/dev/null; done
test -z "$(nm -u own)"
readelf -lW dyn | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
for k in ref own dyn; do timeout 8 env -i LC_ALL=C "./$k" >"$k.out"; done
timeout 8 env -i LC_ALL=C "$musl/lib/libc.so" ./dyn >hosted.out
for k in own dyn hosted; do cmp ref.out "$k.out"; done
test "$(cat ref.out)" = 'native thread attribute images and 13 distinct lifecycle identities passed'

python3 - "$core/libc.so" "$musl/lib/libc.so" <<'PY'
import subprocess,sys
names="""pthread_attr_init pthread_getattr_default_np pthread_attr_destroy
pthread_barrierattr_init pthread_barrierattr_destroy pthread_condattr_init
pthread_condattr_destroy pthread_mutexattr_init pthread_mutexattr_destroy
pthread_rwlock_destroy pthread_rwlockattr_destroy cnd_destroy mtx_destroy""".split()
for i,elf in enumerate(("own",*sys.argv[1:])):
    rows={}
    for line in subprocess.check_output(["readelf","-W","-s" if i==0 else "--dyn-syms",elf],text=True).splitlines():
        f=line.split()
        if len(f)>=8 and f[0].endswith(":") and f[6]!="UND" and f[7] in names:
            assert f[3:6]==["FUNC","GLOBAL","DEFAULT"], (elf,f)
            assert f[7] not in rows,(elf,f)
            rows[f[7]]=f[6],f[1]
    assert set(rows)==set(names) and len(set(rows.values()))==len(names), (elf,rows)
PY
echo 'PASS same-object thread attribute images, canaries and 13 distinct pinned static/owned ELF identities'
