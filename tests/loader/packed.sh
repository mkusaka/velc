#!/usr/bin/env bash
# A library whose packed relative relocations name unaligned places.
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
core=$(realpath "${1:-target/velc}")
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
"$MUSL_PREFIX/bin/musl-gcc" -O2 -Wall -Wextra -Werror -fPIC -shared tests/loader/packed-lib.c \
    -Wl,-z,pack-relative-relocs -o "$d/packed.so"
readelf -rW "$d/packed.so" >"$d/table"
grep -q '\.relr\.dyn' "$d/table"
# At least one place ends in a digit other than 0 and 8.
nm "$d/packed.so" | grep -Eq '[0-9a-f]*[08] D entries$'
"$MUSL_PREFIX/bin/musl-gcc" -O2 -Wall -Wextra -Wno-pedantic -Werror -fPIE -pie tests/loader/packed.c \
    -Wl,--dynamic-linker,"$d/interpreter" -o "$d/run"
for so in "$MUSL_SO" "$core/libc.so"; do
    ln -sf "$so" "$d/interpreter"
    result=$("$d/run" "$d/packed.so") || true
    [[ $result == 43 ]] || { echo "$so: $result" >&2; exit 1; }
done
echo "PASS packed relocations of unaligned places, as with musl"
