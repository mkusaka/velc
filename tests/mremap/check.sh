#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
core=$(realpath "${1:?velc artifacts}"); m=$(realpath "${2:?pinned musl prefix}")
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
export VELC_OUT="$core"
src="$root/tests/mremap/fixture.c"
cd "$out"
bash "$root/tools/velc-cc" --velc-dynamic -O2 -Wall -Wextra -Werror -c "$src" -o pair.o
"$m/bin/musl-gcc" -static -no-pie pair.o -o ref
bash "$root/tools/velc-cc" -Wl,-Map=velc.map pair.o -o velc
bash "$root/tools/velc-cc" --velc-dynamic pair.o -o owned
test -z "$(nm -u velc)"
if readelf -lW velc | grep -Eq 'INTERP|DYNAMIC'; then exit 1; fi
readelf -lW owned | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
test "$(readelf -dW owned | grep -c NEEDED)" = 1
readelf -dW owned | grep -F 'Shared library: [libc.so]' >/dev/null
grep -F 'libvelc.a(linux.o)' velc.map >/dev/null
for f in "$m/lib/libc.so" "$core/libc.so"; do
 readelf --dyn-syms -W "$f" | awk '$8=="mremap" && $4=="FUNC" && $5=="WEAK" && $6=="DEFAULT" {n++} END{exit n!=1}'
done
for k in ref velc owned; do timeout 20 env -i LC_ALL=C "./$k" >"$k.out" 2>"$k.err"; done
for k in velc owned; do cmp ref.out "$k.out"; cmp ref.err "$k.err"; done
echo 'PASS native mremap: nine mapped-content/error cases, weak ABI, static and owned interpreter'
