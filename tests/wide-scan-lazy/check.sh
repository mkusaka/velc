#!/usr/bin/env bash
set -euo pipefail
core=$(realpath "${1:?native artifact directory}"); m=$(realpath "${2:?pinned musl}")
src=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/fixture.c
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
cd "$out"
"${CC:-cc}" -I"$m/include" -Wall -Wextra -Werror -std=c11 -O2 -fPIE -c "$src" -o pair.o
wrap=(--wrap=malloc --wrap=calloc --wrap=realloc)
ld -static -z noexecstack "${wrap[@]}" -o ref "$m/lib/crt1.o" pair.o "$m/lib/libc.a"
ld -static -z noexecstack "${wrap[@]}" -Map=velc.map -o velc "$core/crt1.o" pair.o "$core/libvelc.a"
# Native PIE uses the real owned DSO. The allocator fault is deliberately
# scoped to archive interposition above (DSO binds its own private operations).
ld -pie -z noexecstack "${wrap[@]}" --dynamic-linker "$core/libc.so" -o pie "$core/Scrt1.o" pair.o -L"$core" -lc
test -z "$(nm -u velc)"
if readelf -lW velc | grep -Eq 'INTERP|DYNAMIC'; then exit 1; fi
readelf -lW pie | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
test "$(readelf -dW pie | grep -c NEEDED)" = 1
readelf -dW pie | grep -F 'Shared library: [libc.so]' >/dev/null
grep -F 'libvelc.a(stdio.o)' velc.map >/dev/null
for k in ref velc pie;do timeout 20 env -i LC_ALL=C "./$k" >"$k.out" 2>"$k.err";done
for k in velc pie;do cmp ref.out "$k.out"; cmp ref.err "$k.err";done
for k in ref velc;do timeout 20 env -i LC_ALL=C "./$k" guarded >"$k.guarded";done
cmp ref.guarded velc.guarded
timeout 20 env -i LC_ALL=C ./pie guarded >pie.guarded
cmp ref.guarded pie.guarded
echo 'PASS lazy wide scanf: 4 MiB valid input, mixed UTF-8 widths, invalid tail, allocator denial and 16 KiB guarded threads'
