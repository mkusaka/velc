#!/usr/bin/env bash
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
export VELC_OUT=$(realpath "$1")
musl=$(realpath "$2")
d=$(mktemp -d); trap 'rm -rf "$d"' EXIT
cd "$d"
sdk="$root/tools/velc-cc"
bash "$sdk" --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -c "$here/fixture.c" -o pair.o
"$musl/bin/musl-gcc" -static -no-pie pair.o -o ref
bash "$sdk" pair.o -Wl,-Map=own.map -o own
bash "$sdk" --velc-dynamic pair.o -o dyn
grep -Fq 'libvelc.a(stdio.o)' own.map
test -z "$(nm -u own)"
readelf -lW dyn | grep -F "Requesting program interpreter: $VELC_OUT/libc.so]" >/dev/null
for p in ref own dyn;do timeout 10 "./$p" >"$p.out" 2>"$p.err";test ! -s "$p.err";done
timeout 10 "$musl/lib/libc.so" ./dyn >musl-owned.out 2>musl-owned.err;test ! -s musl-owned.err
cmp ref.out own.out; cmp ref.out dyn.out; cmp ref.out musl-owned.out
python3 - "$VELC_OUT/libc.so" "$musl/lib/libc.so" <<'PY'
import subprocess,sys
aliases={"_IO_getc":"getc","_IO_putc":"putc","_IO_getc_unlocked":"getc_unlocked","_IO_putc_unlocked":"putc_unlocked","_IO_feof_unlocked":"feof","_IO_ferror_unlocked":"ferror"}
for elf in sys.argv[1:]:
    rows={r[7]:r for l in subprocess.check_output(["readelf","--dyn-syms","-W",elf],text=True).splitlines() if len(r:=l.split())>=8 and r[0].endswith(":")}
    for alias,target in (("fgetc_unlocked","getc_unlocked"),("fputc_unlocked","putc_unlocked")):
        assert rows[alias][3:6]==["FUNC","WEAK","DEFAULT"] and rows[alias][1]==rows[target][1], (elf,alias)
    for alias,target in aliases.items():
        assert rows[alias][3:6]==["FUNC","WEAK","DEFAULT"] and rows[alias][1]==rows[target][1], (elf,alias)
    for name in ("__uflow","__overflow","getw","putw"):
        assert rows[name][3:6]==["FUNC","GLOBAL","PROTECTED" if name.startswith("__") else "DEFAULT"],(elf,name)
PY
echo 'PASS ten legacy native stdio symbols, byte/word effects and exact ELF attributes'
