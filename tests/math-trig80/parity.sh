#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."; source tools/env.sh
c=$(realpath "${1:-target/velc}")
parent=${2:-target/tests/math-trig80}; mkdir -p "$parent"
d=$(mktemp -d "$parent/run-XXXXXXXX"); d=$(realpath "$d")
trap 'rm -rf -- "$d"' EXIT
cc="$MUSL_PREFIX/bin/musl-gcc"
for f in sinl cosl sincosl; do
    nm -D --defined-only "$c/libc.so" | grep -E " [Tt] $f\$" >/dev/null
done
ccflags=(-O2 -Wall -Wextra -Werror -fno-builtin -fPIC)
"$cc" "${ccflags[@]}" -c tests/math-trig80/strict.c -o "$d/strict.o"
"$cc" -static -no-pie "$d/strict.o" -o "$d/ref"
ld -static -z noexecstack "$c/crt1.o" "$d/strict.o" "$c/libvelc.a" -o "$d/native"
[[ -z $(nm -u "$d/native") ]]
! readelf -lW "$d/native" | grep -q INTERP
for f in sinl cosl sincosl; do
    nm --defined-only "$d/native" | grep -E " [Tt] $f\$" >/dev/null
done
"$cc" -pie -Wl,--dynamic-linker,"$d/provider" "$d/strict.o" -o "$d/pie"
readelf -lW "$d/pie" | grep -F "Requesting program interpreter: $d/provider" >/dev/null
timeout 45 "$d/ref" | gzip -1 >"$d/ref.gz"
test "$(gzip -dc "$d/ref.gz" | wc -c)" -eq $((792000*32))
timeout 45 "$d/native" | cmp - <(gzip -dc "$d/ref.gz")
ln -sfn "$MUSL_SO" "$d/provider"
timeout 45 "$d/pie" | cmp - <(gzip -dc "$d/ref.gz")
ln -sfn "$c/libc.so" "$d/provider"
timeout 45 "$d/pie" | cmp - <(gzip -dc "$d/ref.gz")
echo 'PASS trig80 native: 792000 raw rows in each of four native runs'
gzip -dc "$d/ref.gz" | sha256sum
"$cc" "${ccflags[@]}" -frounding-math -c tests/math-trig80/unnormal.c -o "$d/unnormal.o"
ld -static -z noexecstack "$c/crt1.o" "$d/unnormal.o" "$c/libvelc.a" -o "$d/unnormal"
timeout 45 "$d/unnormal"
"$cc" "${ccflags[@]}" -DORACLE -c tests/math-trig80/strict.c -o "$d/oracle.o"
ld -static -z noexecstack "$c/crt1.o" "$d/oracle.o" "$c/libvelc.a" -o "$d/oracle"
timeout 45 "$d/oracle" | python3 tests/math-trig80/oracle.py
python3 tests/math-trig80/certificate.py crates/velc-trig80/src/standalone.rs
