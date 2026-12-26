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
for p in static owned;do cmp ref.out "$p.out";done
"$musl/bin/musl-gcc" -static -no-pie "${flags[@]}" "$here/fault.c" -o fault-ref
bash "$sdk" "${flags[@]}" "$here/fault.c" -o fault
for p in fault-ref fault;do timeout 10 env -i LC_ALL=C "./$p" >"$p.out";done
diff fault-ref.out fault.out
echo 'PASS native stdio bulk writev: ordered large pipe writes; size limit, full device and full pipe as with musl'
