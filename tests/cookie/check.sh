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
test "$(wc -l <ref.out)" = 3
bash "$sdk" -O2 -Wall -Wextra -Werror -Wl,--wrap=malloc,--wrap=free "$here/fault.c" -o fault
"$m/bin/musl-gcc" -static -no-pie -O2 -Wall -Wextra -Werror -Wl,--wrap=malloc,--wrap=free "$here/fault.c" -o fault-ref
timeout 20 env -i LC_ALL=C ./fault-ref reference
timeout 20 env -i LC_ALL=C ./fault
echo 'PASS native fopencookie: exact synthetic callbacks static and owned, allocation failure, failed flush, bounds'
bash "$sdk" --velc-dynamic -O2 -Wall -Wextra -Werror -c "$here/mode-guard.c" -o mode.o
"$m/bin/musl-gcc" -static -no-pie mode.o -o mode-ref
bash "$sdk" mode.o -o mode-own
bash "$sdk" --velc-dynamic mode.o -o mode-pie
for k in mode-ref mode-own mode-pie; do timeout 8 env -i LC_ALL=C "./$k" >"$k.out"; done
timeout 8 env -i LC_ALL=C "$m/lib/libc.so" ./mode-pie >mode-hosted.out
for k in mode-own mode-pie mode-hosted; do cmp mode-ref.out "$k.out"; done
cat mode-ref.out
