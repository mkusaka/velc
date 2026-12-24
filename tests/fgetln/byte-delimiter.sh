#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(cd -- "$here/../.." && pwd)
core=$(realpath "${1:?candidate artifacts}")
musl=$(realpath "${2:?pinned musl prefix}")
profile=${3:-standard}
case "$profile" in standard|musl-1.2.6) ;; *) exit 2;; esac
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
export VELC_OUT="$core"
sdk="$root/tools/velc-cc"
cd "$out"
bash "$sdk" --velc-dynamic -std=c11 -Wall -Wextra -Werror -O2 -c "$here/byte-delimiter.c" -o pair.o
"$musl/bin/musl-gcc" -static -no-pie pair.o -o ref
bash "$sdk" -Wl,-Map=own.map pair.o -o own
bash "$sdk" --velc-dynamic pair.o -o dyn
test -z "$(nm -u own)"
grep -F 'libvelc.a(stdio.o)' own.map >/dev/null
readelf -lW dyn | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
for k in ref own dyn; do timeout 10 env -i LC_ALL=C "./$k" >"$k.out"; done
cmp own.out dyn.out
python3 - "$profile" <<'PY'
from pathlib import Path
import sys
compat = sys.argv[1] == "musl-1.2.6"

def expected(ref, mode, byte):
    body = bytes((byte, byte ^ 0x55, byte, byte ^ 0xaa))
    start = int(mode == 1)
    if ref and byte >= 0x80 and mode in (0, 2):
        count = 3
    elif ref and byte >= 0x80 and mode == 3:
        count = 4
    else:
        count = 1
    eof = int(count == len(body))
    nxt = -1 if eof else body[count]
    at = start + count
    after = at if eof else at + 1
    return f"{mode} {byte:02x} {count} {at} {after} {nxt} {eof} 0 0 {body[:count].hex()}"

for name in ("ref", "own"):
    rows = Path(f"{name}.out").read_text().splitlines()
    assert len(rows) == 4*256, (name, len(rows))
    for mode in range(4):
        for byte in range(256):
            row = rows[256*mode+byte]
            want = expected(name=="ref" or compat,mode,byte)
            assert row==want, (name, mode, byte, row, want)
if compat:
    print("PASS getdelim musl-1.2.6 profile: 1024 exact pinned rows in both native modes")
else:
    print("PASS getdelim unsigned delimiters: 1024 owned/static rows each; 640 exact pinned rows, 384 explicitly pinned signed-char differences")
PY
