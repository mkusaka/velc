#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."; source tools/env.sh
c=$(realpath "${1:-target/velc}")
parent=${2:-target/tests/math-tan80}; mkdir -p "$parent"
d=$(mktemp -d "$parent/run-XXXXXXXX"); d=$(realpath "$d")
trap 'rm -rf -- "$d"' EXIT
cc="$MUSL_PREFIX/bin/musl-gcc"
for f in tanl; do
    nm -D --defined-only "$c/libc.so" | grep -E " [Tt] $f\$" >/dev/null
done
ccflags=(-O2 -Wall -Wextra -Werror -fno-builtin -fPIC)
"$cc" "${ccflags[@]}" -c tests/math-tan80/strict.c -o "$d/strict.o"
"$cc" -static -no-pie "$d/strict.o" -o "$d/ref"
ld -static -z noexecstack "$c/crt1.o" "$d/strict.o" "$c/libvelc.a" -o "$d/native"
[[ -z $(nm -u "$d/native") ]]
! readelf -lW "$d/native" | grep -q INTERP
for f in tanl; do
    nm --defined-only "$d/native" | grep -E " [Tt] $f\$" >/dev/null
done
"$cc" -pie -Wl,--dynamic-linker,"$d/provider" "$d/strict.o" -o "$d/pie"
readelf -lW "$d/pie" | grep -F "Requesting program interpreter: $d/provider" >/dev/null
timeout 45 "$d/ref" | gzip -1 >"$d/ref.gz"
test "$(gzip -dc "$d/ref.gz" | wc -c)" -eq $((540000*32))
timeout 45 "$d/native" | cmp - <(gzip -dc "$d/ref.gz")
ln -sfn "$MUSL_SO" "$d/provider"
timeout 45 "$d/pie" | cmp - <(gzip -dc "$d/ref.gz")
ln -sfn "$c/libc.so" "$d/provider"
timeout 45 "$d/pie" | cmp - <(gzip -dc "$d/ref.gz")
echo 'PASS tan80 native: 540000 raw rows in each of four native runs'
gzip -dc "$d/ref.gz" | sha256sum
"$cc" "${ccflags[@]}" -DORACLE -c tests/math-tan80/strict.c -o "$d/oracle.o"
ld -static -z noexecstack "$c/crt1.o" "$d/oracle.o" "$c/libvelc.a" -o "$d/oracle"
timeout 45 "$d/oracle" | python3 tests/math-tan80/oracle.py
