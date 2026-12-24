#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"
source tools/env.sh
c=$(realpath "${1:-target/velc}")
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cc="$MUSL_PREFIX/bin/musl-gcc"
"$cc" -O2 -fno-builtin -c tests/math-sincos/bench.c -o "$d/bench.o"
"$cc" -O2 -fno-builtin -DSEPARATE -c tests/math-sincos/bench.c -o "$d/bench-separate.o"
"$cc" -static -no-pie "$d/bench.o" -o "$d/bench-musl"
ld -static -z noexecstack "$c/crt1.o" "$d/bench.o" "$c/libvelc.a" -o "$d/bench-velc"
ld -static -z noexecstack "$c/crt1.o" "$d/bench-separate.o" "$c/libvelc.a" -o "$d/bench-single"
gcc -no-pie "$d/bench.o" -lm -o "$d/bench-glibc"
getconf GNU_LIBC_VERSION
(cd "$d"; python3 "$root/tests/math-sincos/bench.py")
