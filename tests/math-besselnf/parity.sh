#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"; source tools/env.sh
c=$(realpath "${1:-target/velc}")
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cc="$MUSL_PREFIX/bin/musl-gcc"
for f in strict; do
 "$cc" -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c "tests/math-besselnf/$f.c" -o "$d/$f.o"
 "$cc" -static -no-pie "$d/$f.o" -o "$d/ref"
 ld -static -z noexecstack "$c/crt1.o" "$d/$f.o" "$c/libvelc.a" -o "$d/native"
 "$cc" -pie -Wl,--dynamic-linker,"$d/provider" "$d/$f.o" -o "$d/pie"
 timeout 30 "$d/ref" | gzip -6 >"$d/ref.gz"
 timeout 30 "$d/native" | cmp - <(gzip -dc "$d/ref.gz")
 ln -sfn "$MUSL_SO" "$d/provider"; timeout 30 "$d/pie" | cmp - <(gzip -dc "$d/ref.gz")
 ln -sfn "$c/libc.so" "$d/provider"; timeout 30 "$d/pie" | cmp - <(gzip -dc "$d/ref.gz")
  test "$(gzip -dc "$d/ref.gz" | wc -c)" -eq $((480000*24))
  echo 'PASS besselnf native: 480000 raw rows in each of four native runs'
  gzip -dc "$d/ref.gz"|sha256sum
done
"$cc" -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -DORACLE -c tests/math-besselnf/strict.c -o "$d/oracle.o"
ld -static -z noexecstack "$c/crt1.o" "$d/oracle.o" "$c/libvelc.a" -o "$d/oracle"
timeout 30 "$d/oracle" | python3 tests/math-besselnf/oracle.py
