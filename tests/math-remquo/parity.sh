#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"
source tools/env.sh
c=$(realpath "${1:-target/velc}")
parent=${2:-target/tests/math-remquo}
mkdir -p "$parent"
t=$(mktemp -d "$parent/run-XXXXXXXX"); t=$(realpath "$t")
trap 'rm -rf -- "$t"' EXIT
cc="$MUSL_PREFIX/bin/musl-gcc"
"$cc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c tests/math-remquo/strict.c -o "$t/strict.o"
"$cc" -static -no-pie "$t/strict.o" -o "$t/musl-static"
ld -static -z noexecstack -Map "$t/static.map" "$c/crt1.o" "$t/strict.o" "$c/libvelc.a" -o "$t/velc-static"
[[ -z $(nm -u "$t/velc-static") ]]
! readelf -lW "$t/velc-static" |grep -q INTERP
for name in remquo remquof remainder remainderf drem dremf; do
    nm "$t/velc-static" | grep -E " [TtWw] $name\$" >/dev/null
    nm -D --defined-only "$c/libc.so" | grep -E " [TtWw] $name\$" >/dev/null
done
for x in "" f; do
   # A hex address such as 00000000000e5420 is decimal zero to awk. Compare strings.
   nm -D --defined-only "$c/libc.so" | awk -v a="drem$x" -v b="remainder$x" '
       $3==a { nw++; weak=$1; if ($2!="W") bad=1 }
       $3==b { ns++; strong=$1; if ($2!="T") bad=1 }
       END { exit (bad || nw!=1 || ns!=1 || weak !~ /^[[:xdigit:]]+$/ || weak ~ /^0+$/ || "x" weak != "x" strong) }'
done
"$cc" -pie -Wl,--dynamic-linker,"$t/provider" "$t/strict.o" -o "$t/same-pie"
readelf -lW "$t/same-pie" |grep -F "Requesting program interpreter: $t/provider" >/dev/null
for a in musl velc; do timeout 45 "$t/$a-static" >"$t/$a-static.data"; done
ln -s "$MUSL_SO" "$t/provider"
timeout 45 "$t/same-pie" >"$t/musl-pie.data"
ln -sfn "$c/libc.so" "$t/provider"
timeout 45 "$t/same-pie" >"$t/velc-pie.data"
for x in velc-static musl-pie velc-pie; do cmp "$t/musl-static.data" "$t/$x.data"; done
test "$(wc -c <"$t/musl-static.data")" -eq $((1152000*24))
echo 'PASS remquo native: 1152000 raw comparisons each on static and same-PIE native runtimes'
sha256sum "$t"/{musl-static,velc-static,musl-pie,velc-pie}.data

"$cc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -DORACLE -fPIC -c tests/math-remquo/strict.c -o "$t/oracle.o"
"$cc" -static -no-pie "$t/oracle.o" -o "$t/oracle-musl"
ld -static -z noexecstack "$c/crt1.o" "$t/oracle.o" "$c/libvelc.a" -o "$t/oracle-velc"
timeout 45 "$t/oracle-musl" >"$t/oracle-musl.txt"
timeout 45 "$t/oracle-velc" >"$t/oracle-velc.txt"
cmp "$t/oracle-musl.txt" "$t/oracle-velc.txt"
python3 tests/math-remquo/oracle.py "$t/oracle-velc.txt"
