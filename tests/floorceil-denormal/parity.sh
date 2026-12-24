#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd); cd "$root"
source tools/env.sh
c=$(realpath "${1:-target/velc}"); d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cc="$MUSL_PREFIX/bin/musl-gcc"
f=(-O2 -fno-builtin -fPIC -Wall -Wextra -Werror)
"$cc" "${f[@]}" -c tests/floorceil-denormal/floorceil.c -o "$d/app.o"
"$cc" -static -no-pie "$d/app.o" -o "$d/ref"
ld -static -z noexecstack "$c/crt1.o" "$d/app.o" "$c/libvelc.a" -o "$d/native"
"$cc" -pie -Wl,--dynamic-linker,"$d/provider" "$d/app.o" -o "$d/pie"
"$d/ref" | gzip -1 >"$d/r.gz"
test "$(gzip -dc "$d/r.gz" | wc -c)" -eq $((720000*24))
"$d/native" | cmp - <(gzip -dc "$d/r.gz")
ln -s "$MUSL_SO" "$d/provider"; "$d/pie" | cmp - <(gzip -dc "$d/r.gz")
ln -sfn "$c/libc.so" "$d/provider"; "$d/pie" | cmp - <(gzip -dc "$d/r.gz")
printf 'PASS floor/ceil direct DAZ/FTZ: 720000 raw comparisons each on static and same-PIE native runtimes\n'
gzip -dc "$d/r.gz" | sha256sum
"$cc" "${f[@]}" -DORACLE -c tests/floorceil-denormal/floorceil.c -o "$d/oracle.o"
ld -static -z noexecstack "$c/crt1.o" "$d/oracle.o" "$c/libvelc.a" -o "$d/oracle"
"$d/oracle" | python3 tests/floorceil-denormal/floorceil-oracle.py
