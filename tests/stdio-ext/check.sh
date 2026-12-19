#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(cd -- "$here/../.." && pwd)
core=$(realpath "${1:?velc artifacts}"); m=$(realpath "${2:?pinned musl}")
out=$(mktemp -d);trap 'rm -rf -- "$out"' EXIT
export VELC_OUT="$core"
cd "$out"
bash "$root/tools/velc-cc" --velc-dynamic -O2 -Wall -Wextra -Werror -c "$here/fixture.c" -o pair.o
"$m/bin/musl-gcc" -static -no-pie pair.o -o ref
bash "$root/tools/velc-cc" -Wl,-Map=own.map pair.o -o velc
bash "$root/tools/velc-cc" --velc-dynamic pair.o -o owned
test -z "$(nm -u velc)"
readelf -lW owned | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
grep -F 'libvelc.a(stdio.o)' own.map >/dev/null
for k in ref velc owned;do timeout 20 env -i LC_ALL=C "./$k" >"$k.out" 2>"$k.err";done
for k in velc owned;do cmp ref.out "$k.out";cmp ref.err "$k.err";done
test "$(wc -l <ref.out)" = 19
for dso in "$core/libc.so" "$m/lib/libc.so"; do
 readelf --dyn-syms -W "$dso" | awk '$8=="__fpurge" && $4=="FUNC" && $5=="GLOBAL" && $6=="DEFAULT"{a=$2} $8=="fpurge" && $4=="FUNC" && $5=="WEAK" && $6=="DEFAULT"{b=$2} END{exit a==""||a!=b}'
done
bash "$root/tools/velc-cc" --velc-dynamic -O2 -Wall -Wextra -Werror -c "$here/direction.c" -o direction.o
"$m/bin/musl-gcc" -static -no-pie direction.o -o d-ref
bash "$root/tools/velc-cc" direction.o -o d-velc
bash "$root/tools/velc-cc" --velc-dynamic direction.o -o d-owned
for k in ref velc owned; do timeout 20 env -i LC_ALL=C "./d-$k" >"d-$k.out"; done
for k in velc owned; do cmp d-ref.out "d-$k.out"; done
test "$(wc -l <d-ref.out)" = 28
bash "$root/tools/velc-cc" --velc-dynamic -O2 -Wall -Wextra -Werror -c "$here/readptr.c" -o readptr.o
"$m/bin/musl-gcc" -static -no-pie readptr.o -o p-ref
bash "$root/tools/velc-cc" readptr.o -o p-velc
bash "$root/tools/velc-cc" --velc-dynamic readptr.o -o p-owned
for k in ref velc owned; do timeout 20 env -i LC_ALL=C "./p-$k" >"p-$k.out"; done
for k in velc owned; do cmp p-ref.out "p-$k.out"; done
test "$(wc -l <p-ref.out)" = 21
echo 'PASS native stdio_ext: 19 FILE state, 28 direction, 21 borrowed window records and fpurge weak identity, static and owned'
