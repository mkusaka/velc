#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"
source tools/env.sh
c=$(realpath "${1:-target/velc}")
parent=${2:-target/tests/math-adjacent80}
mkdir -p "$parent"
t=$(mktemp -d "$parent/run-XXXXXXXX"); t=$(realpath "$t")
trap 'rm -rf -- "$t"' EXIT
cc="$MUSL_PREFIX/bin/musl-gcc"
"$cc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c tests/math-adjacent80/smoke.c -o "$t/strict.o"
"$cc" -static -no-pie "$t/strict.o" -o "$t/musl-static"
ld -static -z noexecstack -Map "$t/static.map" "$c/crt1.o" "$t/strict.o" "$c/libvelc.a" -o "$t/velc-static"
[[ -z $(nm -u "$t/velc-static") ]]
! readelf -lW "$t/velc-static" |grep -q INTERP
for name in nextafterl nexttowardl; do
    nm "$t/velc-static" | grep -E " [Tt] $name\$" >/dev/null
    nm -D --defined-only "$c/libc.so" | grep -E " [Tt] $name\$" >/dev/null
done
for exe in "$MUSL_SO" "$c/libc.so"; do
    symbols=$(nm -D --defined-only "$exe" | awk '$3=="nextafterl" || $3=="nexttowardl" { print $1 }' | sort -u)
    test "$(wc -l <<< "$symbols")" -eq 2
done
"$cc" -pie -Wl,--dynamic-linker,"$t/provider" "$t/strict.o" -o "$t/same-pie"
readelf -lW "$t/same-pie" |grep -F "Requesting program interpreter: $t/provider" >/dev/null
for a in musl velc; do timeout 45 "$t/$a-static" >"$t/$a-static.data"; done
ln -s "$MUSL_SO" "$t/provider"
timeout 45 "$t/same-pie" >"$t/musl-pie.data"
ln -sfn "$c/libc.so" "$t/provider"
timeout 45 "$t/same-pie" >"$t/velc-pie.data"
for x in velc-static musl-pie velc-pie; do cmp "$t/musl-static.data" "$t/$x.data"; done
test "$(wc -c <"$t/musl-static.data")" -eq $((211200*24))
echo 'PASS binary80 adjacency: 211200 raw comparisons each on static and same-PIE native runtimes'
sha256sum "$t"/{musl-static,velc-static,musl-pie,velc-pie}.data

"$cc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin tests/math-adjacent80/oracle.c -ldl -o "$t/oracle"
python3 tests/math-adjacent80/oracle.py "$MUSL_SO" "$t/oracle" "$c/libvelc.so"
