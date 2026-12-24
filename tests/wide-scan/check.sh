#!/usr/bin/env bash
set -euo pipefail
core=$(realpath "${1:?velc core}"); m=$(realpath "${2:?musl prefix}")
src=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)/fixture.c
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
cd "$out"
"${CC:-cc}" -I"$m/include" -Wall -Wextra -Werror -std=c11 -O2 -fPIE -c "$src" -o pair.o
ld -static -z noexecstack -o ref "$m/lib/crt1.o" pair.o "$m/lib/libc.a"
ld -static -z noexecstack -Map=velc.map -o velc "$core/crt1.o" pair.o "$core/libvelc.a"
ld -pie -z noexecstack --dynamic-linker "$core/libc.so" -o pie "$core/Scrt1.o" pair.o -L"$core" -lc
test -z "$(nm -u velc)"
if readelf -lW velc | grep -Eq 'INTERP|DYNAMIC'; then exit 1; fi
readelf -lW pie | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
test "$(readelf -dW pie | grep -c NEEDED)" = 1
readelf -dW pie | grep -F 'Shared library: [libc.so]' >/dev/null
test -z "$(nm -D --undefined-only "$core/libc.so")"
grep -F 'libvelc.a(stdio.o)' velc.map >/dev/null
grep -F 'libvelc.a(scan.o)' velc.map >/dev/null
for k in ref velc pie; do timeout 20 env -i LC_ALL=C "./$k" >"$k.out" 2>"$k.err"; done
test "$(wc -l <ref.out)" = 411
for k in velc pie; do cmp ref.out "$k.out"; cmp ref.err "$k.err"; done
for sym in fwscanf swscanf wscanf vfwscanf vswscanf vwscanf; do
  for obj in "$m/lib/libc.so" "$core/libc.so"; do
    readelf --dyn-syms -W "$obj" | awk -v s="$sym" '$8==s&&$4=="FUNC"&&$5=="GLOBAL"&&$6=="DEFAULT"{n++} END{exit n!=1}'
    readelf --dyn-syms -W "$obj" | awk -v s="__isoc99_$sym" '$8==s&&$4=="FUNC"&&$5=="WEAK"&&$6=="DEFAULT"{n++} END{exit n!=1}'
  done
done
echo 'PASS native wide scanf: 411 exact records, twelve native owned symbols, static and owned interpreter'
"${CC:-cc}" -I"$m/include" -Wall -Wextra -Werror -std=c11 -O2 -fPIE -frounding-math -c "$(dirname "$src")/fenv.c" -o float.o
ld -static -z noexecstack -o float-ref "$m/lib/crt1.o" float.o "$m/lib/libc.a"
ld -static -z noexecstack -o float-velc "$core/crt1.o" float.o "$core/libvelc.a"
ld -pie -z noexecstack --dynamic-linker "$core/libc.so" -o float-pie "$core/Scrt1.o" float.o -L"$core" -lc
test -z "$(nm -u float-velc)"
readelf -lW float-pie | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
for k in ref velc pie; do timeout 20 env -i LC_ALL=C "./float-$k" >"$k.float.out" 2>"$k.float.err"; done
test "$(wc -l <ref.float.out)" = 312
for k in velc pie; do cmp ref.float.out "$k.float.out"; cmp ref.float.err "$k.float.err"; done
echo 'PASS native wide scanf fenv: 312 exact binary32/64/80 rows under four rounding modes'
