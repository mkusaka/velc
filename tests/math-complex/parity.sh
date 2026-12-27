#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"
source tools/env.sh
c=$(realpath "${1:-target/velc}")
parent=${2:-target/tests/math-complex}
mkdir -p "$parent"
t=$(mktemp -d "$parent/run-XXXXXXXX"); t=$(realpath "$t")
trap 'rm -rf -- "$t"' EXIT
cc="$MUSL_PREFIX/bin/musl-gcc"
"$cc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c tests/math-complex/strict.c -o "$t/strict.o"
"$cc" -static -no-pie "$t/strict.o" -o "$t/musl-static"
ld -static -z noexecstack -Map "$t/static.map" "$c/crt1.o" "$t/strict.o" "$c/libvelc.a" -o "$t/velc-static"
[[ -z $(nm -u "$t/velc-static") ]]
! readelf -lW "$t/velc-static" |grep -q INTERP
nm --defined-only "$c/libvelc.a" >"$t/archive.names" 2>/dev/null
for name in creal crealf creall cimag cimagf cimagl conj conjf conjl cproj cprojf cprojl cabs cabsf carg cargf; do
    grep -E " T $name\$" "$t/archive.names" >/dev/null  # creal and cimag are macros in the fixture
    nm -D --defined-only "$c/libc.so" | grep -E " [Tt] $name\$" >/dev/null
done
"$cc" -pie -Wl,--dynamic-linker,"$t/provider" "$t/strict.o" -o "$t/same-pie"
readelf -lW "$t/same-pie" |grep -F "Requesting program interpreter: $t/provider" >/dev/null
timeout 45 "$t/musl-static" | gzip -1 >"$t/pinned.gz"
test "$(gzip -dc "$t/pinned.gz" | wc -c)" -eq $((2048000*32))
timeout 45 "$t/velc-static" | cmp - <(gzip -dc "$t/pinned.gz")
ln -s "$MUSL_SO" "$t/provider"
timeout 45 "$t/same-pie" | cmp - <(gzip -dc "$t/pinned.gz")
ln -sfn "$c/libc.so" "$t/provider"
timeout 45 "$t/same-pie" | cmp - <(gzip -dc "$t/pinned.gz")
echo 'PASS complex native: 2048000 raw comparisons each on static and same-PIE native runtimes'
gzip -dc "$t/pinned.gz" | sha256sum

"$cc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -DORACLE -fPIC -c tests/math-complex/strict.c -o "$t/oracle.o"
"$cc" -static -no-pie "$t/oracle.o" -o "$t/oracle-musl"
ld -static -z noexecstack "$c/crt1.o" "$t/oracle.o" "$c/libvelc.a" -o "$t/oracle-velc"
timeout 45 "$t/oracle-musl" >"$t/oracle-musl.txt"
timeout 45 "$t/oracle-velc" >"$t/oracle-velc.txt"
cmp "$t/oracle-musl.txt" "$t/oracle-velc.txt"
python3 tests/math-complex/oracle.py "$t/oracle-velc.txt"
api="$VELC_REFS/libc-test/src/api/complex.c"
test "$(git -C "$VELC_REFS/libc-test" rev-parse HEAD)" = 18e28496adee3d84fefdda6efcb9c5b8996a2398
git -C "$VELC_REFS/libc-test" diff --quiet HEAD -- src/api/complex.c
{
  echo '#include <complex.h>'
  echo 'void selected_original_signatures(void) {'
  grep -E '= (creal[fl]?|cimag[fl]?|conj[fl]?|cproj[fl]?|cabsf?|cargf?);' "$api"
  echo '}'
} >"$t/sdk.c"
test "$(grep -c ' = ' "$t/sdk.c")" = 16
"$cc" -std=c11 -Werror -fno-builtin -I "$root/abi/musl/include" -c "$t/sdk.c" -o "$t/sdk.o"
echo 'PASS complex original SDK signatures: 16'
