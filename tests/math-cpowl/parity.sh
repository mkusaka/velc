#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"; source tools/env.sh
c=$(realpath "${1:-target/velc}")
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cc="$MUSL_PREFIX/bin/musl-gcc"
for f in strict; do
 "$cc" -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c "tests/math-cpowl/$f.c" -o "$d/$f.o"
 "$cc" -static -no-pie "$d/$f.o" -o "$d/ref"
 ld -static -z noexecstack "$c/crt1.o" "$d/$f.o" "$c/libvelc.a" -o "$d/native"
 "$cc" -pie -Wl,--dynamic-linker,"$d/provider" "$d/$f.o" -o "$d/pie"
 "$d/ref" | gzip -1 >"$d/ref.gz"
 "$d/native" | cmp - <(gzip -dc "$d/ref.gz")
 ln -sfn "$MUSL_SO" "$d/provider"; "$d/pie" | cmp - <(gzip -dc "$d/ref.gz")
 ln -sfn "$c/libc.so" "$d/provider"; "$d/pie" | cmp - <(gzip -dc "$d/ref.gz")
  test "$(gzip -dc "$d/ref.gz" | wc -c)" -eq $((240000*40))
  echo 'PASS cpowl native: 240000 raw rows in each of four native runs'
  gzip -dc "$d/ref.gz"|sha256sum
done
"$cc" -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -DORACLE -c tests/math-cpowl/strict.c -o "$d/oracle.o"
ld -static -z noexecstack "$c/crt1.o" "$d/oracle.o" "$c/libvelc.a" -o "$d/oracle"
"$d/oracle" | python3 tests/math-cpowl/oracle.py
"$cc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c tests/math-cpowl/limits.c -o "$d/limits.o"
"$cc" -static -no-pie "$d/limits.o" -o "$d/limits-ref"
ld -static -z noexecstack "$c/crt1.o" "$d/limits.o" "$c/libvelc.a" -o "$d/limits-native"
"$d/limits-ref" >"$d/limits.txt"
"$d/limits-native" | cmp - "$d/limits.txt"
cat "$d/limits.txt"
! nm -g "$d/native" | grep -q '__mulxc3'
