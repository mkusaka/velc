#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(cd -- "$here/../.." && pwd)
core=$(realpath "${1:?velc artifacts}");m=$(realpath "${2:?pinned musl}")
out=$(mktemp -d);trap 'rm -rf -- "$out"' EXIT
export VELC_OUT="$core"
cd "$out"
sdk="$root/tools/velc-cc"
bash "$sdk" --velc-dynamic -O2 -Wall -Wextra -Werror -c "$here/fixture.c" -o pair.o
"$m/bin/musl-gcc" -static -no-pie pair.o -o ref
bash "$sdk" -Wl,-Map=velc.map pair.o -o velc
bash "$sdk" --velc-dynamic pair.o -o owned
test -z "$(nm -u velc)"
readelf -lW owned | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
grep -F 'libvelc.a(stdio.o)' velc.map >/dev/null
for k in ref velc owned;do timeout 20 env -i LC_ALL=C "./$k" >"$k.out" 2>"$k.err";done
for k in velc owned;do cmp ref.out "$k.out"; cmp ref.err "$k.err";done
test "$(wc -l <ref.out)" = 6
wraps=-Wl,--wrap=malloc,--wrap=free,--wrap=realloc
"$m/bin/musl-gcc" -static -no-pie -O2 -Wall -Wextra -Werror $wraps "$here/fault.c" -o fault-ref
bash "$sdk" -O2 -Wall -Wextra -Werror $wraps "$here/fault.c" -o fault
for k in fault-ref fault;do timeout 20 env -i LC_ALL=C "./$k" >"$k.out";done
diff fault-ref.out fault.out
bash "$sdk" --velc-dynamic -O2 -Wall -Wextra -Werror -c "$here/buffered.c" -o buffered.o
"$m/bin/musl-gcc" -static -no-pie buffered.o -o b-ref
bash "$sdk" buffered.o -o b-velc
bash "$sdk" --velc-dynamic buffered.o -o b-owned
bash "$sdk" -static-pie buffered.o -o b-pie
for k in ref velc owned pie; do timeout 20 env -i LC_ALL=C "./b-$k" >"b-$k.out"; done
for k in velc owned pie; do cmp b-ref.out "b-$k.out"; done
test "$(wc -l <b-ref.out)" = 11
wraps=-Wl,--wrap=free,--wrap=realloc
"$m/bin/musl-gcc" -static -no-pie -O2 -Wall -Wextra -Werror $wraps "$here/buffer-fault.c" -o buffered-fault-ref
bash "$sdk" -O2 -Wall -Wextra -Werror $wraps "$here/buffer-fault.c" -o buffered-fault
for k in buffered-fault-ref buffered-fault;do timeout 20 env -i LC_ALL=C "./$k" >"$k.out";done
diff buffered-fault-ref.out buffered-fault.out
echo 'PASS native open_wmemstream: exact wchar cursor, publication, orientation and allocation failures, 11 explicit buffer plan and publish rows'
