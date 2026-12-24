#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"
source tools/env.sh
c=$(realpath "${1:-target/velc}")
parent=${2:-target/tests/math-hypot80}
mkdir -p "$parent"
t=$(mktemp -d "$parent/run-XXXXXXXX"); t=$(realpath "$t")
trap 'rm -rf -- "$t"' EXIT
cc="$MUSL_PREFIX/bin/musl-gcc"
"$cc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c tests/math-hypot80/strict.c -o "$t/strict.o"
"$cc" -static -no-pie "$t/strict.o" -o "$t/musl-static"
ld -static -z noexecstack -Map "$t/static.map" "$c/crt1.o" "$t/strict.o" "$c/libvelc.a" -o "$t/velc-static"
[[ -z $(nm -u "$t/velc-static") ]]
! readelf -lW "$t/velc-static" |grep -q INTERP
for name in hypotl cabsl; do
    nm "$t/velc-static" | grep -E " [Tt] $name\$" >/dev/null
    nm -D --defined-only "$c/libc.so" | grep -E " [Tt] $name\$" >/dev/null
done
"$cc" -pie -Wl,--dynamic-linker,"$t/provider" "$t/strict.o" -o "$t/same-pie"
readelf -lW "$t/same-pie" |grep -F "Requesting program interpreter: $t/provider" >/dev/null
timeout 45 "$t/musl-static" | gzip -1 >"$t/pinned.gz"
test "$(gzip -dc "$t/pinned.gz" | wc -c)" -eq $((384000*24))
timeout 45 "$t/velc-static" | cmp - <(gzip -dc "$t/pinned.gz")
ln -s "$MUSL_SO" "$t/provider"
timeout 45 "$t/same-pie" | cmp - <(gzip -dc "$t/pinned.gz")
ln -sfn "$c/libc.so" "$t/provider"
timeout 45 "$t/same-pie" | cmp - <(gzip -dc "$t/pinned.gz")
echo 'PASS hypot80 native: 384000 raw comparisons each on static and same-PIE native runtimes'
gzip -dc "$t/pinned.gz" | sha256sum

"$cc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -DORACLE -fPIC -c tests/math-hypot80/strict.c -o "$t/oracle.o"
"$cc" -static -no-pie "$t/oracle.o" -o "$t/oracle-musl"
ld -static -z noexecstack "$c/crt1.o" "$t/oracle.o" "$c/libvelc.a" -o "$t/oracle-velc"
timeout 45 "$t/oracle-musl" >"$t/oracle-musl.txt"
timeout 45 "$t/oracle-velc" >"$t/oracle-velc.txt"
cmp "$t/oracle-musl.txt" "$t/oracle-velc.txt"
python3 tests/math-hypot80/oracle.py "$t/oracle-velc.txt"

# Original upstream API assignment, retaining the stock function-pointer type.
api="$VELC_REFS/libc-test/src/api/complex.c"
signature=$(grep -F '{long double(*p)(long double complex) = cabsl;}' "$api")
printf '#include <complex.h>\nvoid upstream_cabsl(void) {\n%s\n}\n' "$signature" >"$t/signature.c"
cc -std=c11 -Werror -Werror=implicit-function-declaration -isystem abi/musl/include \
   -c "$t/signature.c" -o "$t/signature.o"
echo 'PASS hypot80 original cabsl SDK signature'
