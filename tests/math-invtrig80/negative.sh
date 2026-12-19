#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."; source tools/env.sh
c=$(realpath "${1:-target/velc}")
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cp crates/velc-x87round/src/* "$d/"
sed -i '/^[[:space:]]*fabs[[:space:]]*$/d' "$d/invtrig80.S"
! cmp -s crates/velc-x87round/src/invtrig80.S "$d/invtrig80.S"
verus --compile --crate-name velc_x87round --crate-type lib --edition 2024 \
    -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 \
    --emit obj -o "$d/x87round.o" "$d/standalone.rs"
"$MUSL_PREFIX/bin/musl-gcc" -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c tests/math-invtrig80/endpoint.c -o "$d/endpoint.o"
ld -static -z noexecstack "$c/crt1.o" "$d/endpoint.o" "$d/x87round.o" "$c/libvelc.a" -o "$d/negative"
if "$d/negative"; then exit 1; else test "$?" = 1; fi
echo 'PASS invtrig80 native mutation: deleting endpoint FABS produces the wrong signed zero'
