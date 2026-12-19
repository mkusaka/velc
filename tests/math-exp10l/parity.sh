#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"; source tools/env.sh
c=$(realpath "${1:-target/velc}")
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cc="$MUSL_PREFIX/bin/musl-gcc"
for f in strict; do
 "$cc" -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c "tests/math-exp10l/$f.c" -o "$d/$f.o"
 "$cc" -static -no-pie "$d/$f.o" -o "$d/ref"
 ld -static -z noexecstack "$c/crt1.o" "$d/$f.o" "$c/libvelc.a" -o "$d/native"
 "$cc" -pie -Wl,--dynamic-linker,"$d/provider" "$d/$f.o" -o "$d/pie"
 "$d/ref" | gzip -1 >"$d/ref.gz"
 "$d/native" | cmp - <(gzip -dc "$d/ref.gz")
 ln -sfn "$MUSL_SO" "$d/provider"; "$d/pie" | cmp - <(gzip -dc "$d/ref.gz")
 ln -sfn "$c/libc.so" "$d/provider"; "$d/pie" | cmp - <(gzip -dc "$d/ref.gz")
  test "$(gzip -dc "$d/ref.gz" | wc -c)" -eq $((480000*24))
  echo 'PASS exp10l native: 480000 raw rows in each of four native runs'
  gzip -dc "$d/ref.gz"|sha256sum
done
"$cc" -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -DORACLE -c tests/math-exp10l/strict.c -o "$d/oracle.o"
ld -static -z noexecstack "$c/crt1.o" "$d/oracle.o" "$c/libvelc.a" -o "$d/oracle"
"$d/oracle" | python3 tests/math-exp10l/oracle.py
for image in "$d/native" "$c/libc.so"; do
  readelf -Ws "$image" | awk '
    $4=="FUNC" && $5=="GLOBAL" && $7!="UND" && $8=="exp10l" { value=$2 }
    $4=="FUNC" && $5=="WEAK" && $7!="UND" && $8=="pow10l" { weak=$2 }
    END { exit !(value!="" && value==weak) }
  '
done
echo 'PASS exp10l pow10l weak co-address in static and dynamic ELF'
