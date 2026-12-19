#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(cd -- "$here/../.." && pwd)
core=$(realpath "${1:?velc artifacts}")
musl=$(realpath "${2:?pinned musl prefix}")
expected=${3:?standard or aliases}
case "$expected" in standard|aliases) ;; *) exit 2;; esac
export VELC_OUT=$core
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
cd "$out"
sdk="$root/tools/velc-cc"
bash "$sdk" --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -c "$here/fixture.c" -o pair.o
"$musl/bin/musl-gcc" -static -no-pie pair.o -o ref
bash "$sdk" -Wl,-Map=own.map pair.o -o own
bash "$sdk" --velc-dynamic pair.o -o dyn
grep -F 'libvelc.a(stdio.o)' own.map >/dev/null
test -z "$(nm -u own)"
readelf -lW dyn | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
timeout 8 env -i LC_ALL=C ./ref aliases >ref.out
timeout 8 env -i LC_ALL=C "$musl/lib/libc.so" ./dyn aliases >hosted.out
cmp ref.out hosted.out
for k in own dyn; do
    timeout 8 env -i LC_ALL=C "./$k" "$expected" >"$k.out"
    cmp ref.out "$k.out"
done
test "$(cat ref.out)" = "native stdio alias addresses and owned FILE effects passed"

ar p "$core/libvelc.a" stdio.o >stdio.o
python3 - "$expected" stdio.o "$core/libc.so" "$musl/lib/libc.so" <<'PY'
import subprocess, sys
policy, *files=sys.argv[1:]
targets="clearerr feof ferror fflush fgets fileno fputs fread fwrite".split()
pairs={x+"_unlocked":x for x in targets}
legacy={"_IO_getc":"getc","_IO_putc":"putc","_IO_getc_unlocked":"getc_unlocked",
        "_IO_putc_unlocked":"putc_unlocked","_IO_feof_unlocked":"feof","_IO_ferror_unlocked":"ferror",
        "fgetc_unlocked":"getc_unlocked","fputc_unlocked":"putc_unlocked"}
for index,file in enumerate(files):
    flags="-s" if index==0 else "--dyn-syms"
    symbols={r[7]:r for line in subprocess.check_output(["readelf","-W",flags,file],text=True).splitlines()
        if len(r:=line.split())>=8 and r[0].endswith(":") and r[6]!="UND"}
    def key(row):
        # A relocatable may have several function sections starting at zero.
        return row[6], int(row[1],16)
    for alias,target in (pairs|legacy).items():
        row=symbols[alias]; orig=symbols[target]
        assert row[3:6]==["FUNC","WEAK","DEFAULT"] and orig[3:6]==["FUNC","GLOBAL","DEFAULT"], (file,row,orig)
        wanted=alias in legacy or index==2 or policy=="aliases"
        assert (key(row)==key(orig))==wanted, (file,alias,target,wanted)
    for name in ("getc","putc","getchar","putchar"):
        assert key(symbols[name])!=key(symbols[name+"_unlocked"]), (file,name)
PY
echo "PASS stdio alias policy ($expected): GNU ELF bindings/addresses, unchanged raw character calls, four ownership modes"
