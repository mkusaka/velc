#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(cd -- "$here/../.." && pwd)
core=$(realpath "${1:?candidate artifacts}"); musl=$(realpath "${2:?pinned musl}")
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
export VELC_OUT="$core"
cd "$out"
sdk="$root/tools/velc-cc"
flags=(-std=c11 -O2 -Wall -Wextra -Werror)
bash "$sdk" --velc-dynamic "${flags[@]}" -c "$here/pipe.c" -o pipe.o
"$musl/bin/musl-gcc" -static -no-pie pipe.o -o ref
bash "$sdk" -Wl,-Map=candidate.map pipe.o -o static
bash "$sdk" --velc-dynamic pipe.o -o owned
test -z "$(nm -u static)"
grep -F 'libvelc.a(stdio.o)' candidate.map >/dev/null
readelf -lW owned | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
for p in ref static owned;do timeout 10 env -i LC_ALL=C "./$p" >"$p.out";done
printf 'pipe bytes:262200 digest:c343f8a1f3ade908\n' | cmp - ref.out
for p in static owned;do cmp ref.out "$p.out"; timeout 10 env -i LC_ALL=C "./$p" backpressure;done
bash "$sdk" "${flags[@]}" -Wl,--wrap=writev,--wrap=write "$here/fault.c" -o fault
for i in 1 2 3 4;do timeout 10 env -i LC_ALL=C ./fault "$i";done
echo 'PASS native stdio bulk writev: ordered large pipe writes, nonblocking rollback, EINTR, short progress and invalid syscall count'
