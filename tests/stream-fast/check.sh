#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(cd -- "$here/../.." && pwd)
core=$(realpath "${1:?velc artifacts}"); m=$(realpath "${2:?pinned musl prefix}")
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
export VELC_OUT="$core"
cd "$out"
"${CC:-cc}" -I"$m/include" -O2 -Wall -Wextra -Werror -fPIC -c "$here/fixture.c" -o pair.o
"$m/bin/musl-gcc" -static -no-pie pair.o -o ref
bash "$root/tools/velc-cc" -Wl,-Map=velc.map pair.o -o velc
bash "$root/tools/velc-cc" --velc-dynamic pair.o -o owned
test -z "$(nm -u velc)"
if readelf -lW velc | grep -Eq 'INTERP|DYNAMIC'; then exit 1; fi
readelf -lW owned | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
test "$(readelf -dW owned | grep -c NEEDED)" = 1
readelf -dW owned | grep -F 'Shared library: [libc.so]' >/dev/null
grep -F 'libvelc.a(stdio.o)' velc.map >/dev/null
for k in ref velc owned; do
  timeout 20 env -i LC_ALL=C "$out/$k" >"$k.out" 2>"$k.err"
  timeout 20 env -i LC_ALL=C "$out/$k" pthread-exit >"$k.exit.out" 2>"$k.exit.err"
  test ! -s "$k.err"; test ! -s "$k.exit.err"
done
for k in velc owned; do cmp ref.out "$k.out"; cmp ref.exit.out "$k.exit.out";done
printf 'last-thread-flush' | cmp - ref.exit.out
echo 'PASS native stdio fast lock: 12096 contended/recursive records, 32 TCB lifetimes, single/multi fork+exec and last pthread exit, both native linkages'
