#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(cd -- "$here/../.." && pwd)
core=$(realpath "${1:?candidate artifacts}")
musl=$(realpath "${2:?pinned musl prefix}")
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
export VELC_OUT="$core"
cd "$out"
sdk="$root/tools/velc-cc"
bash "$sdk" --velc-dynamic -std=c11 -Wall -Wextra -Werror -O2 -c "$here/fixture.c" -o pair.o
"$musl/bin/musl-gcc" -static -no-pie pair.o -o ref
bash "$sdk" -Wl,-Map=own.map pair.o -o own
bash "$sdk" --velc-dynamic pair.o -o dyn
bash "$sdk" -static-pie pair.o -o pie
test -z "$(nm -u own)"
test -z "$(nm -u pie)"
grep -F 'libvelc.a(stdio.o)' own.map >/dev/null
readelf -lW dyn | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
for k in ref own dyn pie; do timeout 10 env -i LC_ALL=C "./$k" >"$k.out"; done
for k in own dyn pie; do cmp ref.out "$k.out"; done
test "$(wc -l <ref.out)" = 11
"$musl/bin/musl-gcc" -static -no-pie -std=c11 -Wall -Wextra -Werror -O2 -Wl,--wrap=realloc,--wrap=free "$here/fault.c" -o fault-ref
bash "$sdk" -std=c11 -Wall -Wextra -Werror -O2 -Wl,--wrap=realloc,--wrap=free "$here/fault.c" -o fault
for k in fault-ref fault; do timeout 10 env -i LC_ALL=C "./$k" >"$k.out"; done
diff fault-ref.out fault.out
echo 'PASS native fgetln: contiguous/cached and spill lines, 11 exact fd/pipe/EOF/error records, rollback and close ownership'
# Same object over the four owned/reference ELF profiles. Distinguish a
# cached-prefix search from scanning or consuming beyond a delimiter.
bash "$sdk" --velc-dynamic -std=c11 -Wall -Wextra -Werror -O2 -c "$here/batch.c" -o batch.o
"$musl/bin/musl-gcc" -static -no-pie batch.o -o batch-ref
bash "$sdk" batch.o -o batch-own
bash "$sdk" --velc-dynamic batch.o -o batch-dyn
bash "$sdk" -static-pie batch.o -o batch-pie
for k in ref own dyn pie; do timeout 10 env -i LC_ALL=C "./batch-$k" >"batch-$k.out"; done
for k in own dyn pie; do cmp batch-ref.out "batch-$k.out"; done
"$musl/bin/musl-gcc" -static -no-pie -std=c11 -Wall -Wextra -Werror -O2 -Wl,--wrap=realloc "$here/batch-fault.c" -o batch-fault-ref
bash "$sdk" -std=c11 -Wall -Wextra -Werror -O2 -Wl,--wrap=realloc "$here/batch-fault.c" -o batch-fault
for k in batch-fault-ref batch-fault; do timeout 10 env -i LC_ALL=C "./$k" >"$k.out"; done
diff batch-fault-ref.out batch-fault.out
echo 'PASS getline/getdelim: cached boundary matrix and identical fail-before-next-byte realloc ordering'
bash "$here/byte-delimiter.sh" "$core" "$musl"
