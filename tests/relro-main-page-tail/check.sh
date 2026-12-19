#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(cd -- "$here/../.." && pwd)
core=$(realpath "${1:?velc artifacts}")
musl=$(realpath "${2:?pinned musl prefix}")
export VELC_OUT="$core"
sdk=${VELC_SDK_TOOL:-"$root/tools/velc-cc"}
cc=${VELC_CC:-cc}
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
cd "$out"
bash "$sdk" --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -c "$here/main.c" -o pair.o
bash "$sdk" pair.o -o native-static
bash "$sdk" --velc-dynamic pair.o -o native-pie
# Same compiler, linker flags, SDK startup and user object, only the real
# interpreter path and C runtime library differ. No ELF editing or hand asm.
"$cc" -fPIC -nostdlib -pie \
    -Wl,-z,noexecstack,--hash-style=both,-z,nocopyreloc,-z,now,-z,relro,-z,text \
    -Wl,"--dynamic-linker=$musl/lib/libc.so" \
    "$core/Scrt1.o" pair.o -L"$musl/lib" -l:libc.so -o musl-pie
test -z "$(nm -u native-static)"
readelf -Wl native-pie | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
readelf -Wl musl-pie | grep -F "Requesting program interpreter: $musl/lib/libc.so]" >/dev/null
python3 - <<'PY'
import subprocess

def geometry(file):
    relro = None
    data = []
    for line in subprocess.check_output(["readelf", "-Wl", file], text=True).splitlines():
        w = line.split()
        if not w or w[0] not in ("LOAD", "GNU_RELRO"):
            continue
        vaddr, filesz, memsz = (int(w[i], 16) for i in (2, 4, 5))
        if w[0] == "GNU_RELRO":
            assert relro is None
            relro = vaddr, filesz, memsz
        elif "W" in "".join(w[6:-1]):
            assert "E" not in "".join(w[6:-1])
            data.append((vaddr, vaddr + memsz))
    assert relro is not None
    start, filesz, memsz = relro
    assert len(data) == 1, (file, data)
    lo, hi = data[0]
    end = start + memsz
    assert lo <= start < hi == start + filesz < end, (file, data, relro)
    assert end % 4096 == 0 and (hi - 1)//4096 == (end - 1)//4096
    return start - lo, filesz, end - hi

native, pinned = (geometry(f) for f in ("native-pie", "musl-pie"))
assert native == pinned, (native, pinned)
print(f"verified compiler-emitted identical RELRO page tail: {native[2]} bytes")
PY
for impl in musl-pie native-static native-pie; do
    timeout 8 env -i LC_ALL=C "./$impl" >"$impl.0"
    timeout 8 env -i LC_ALL=C "./$impl" argument >"$impl.1"
done
printf '%s\n' 'ordinary RELRO tail' >expected.0
printf '%s\n' 'extra argument' >expected.1
# In addition to the independently linked reference, run the exact same native PIE.
timeout 8 env -i LC_ALL=C "$musl/lib/libc.so" ./native-pie >same.0
timeout 8 env -i LC_ALL=C "$musl/lib/libc.so" ./native-pie argument >same.1
cmp expected.0 same.0;cmp expected.1 same.1
for impl in musl-pie native-static native-pie; do
    cmp expected.0 "$impl.0"; cmp expected.1 "$impl.1"
done
echo 'PASS owned executable GNU RELRO page-tail compatibility (same C and startup objects, pinned musl comparison)'
