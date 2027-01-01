#!/usr/bin/env bash
set -euo pipefail
source tools/env.sh
w=$(mktemp -d)
trap 'rm -rf "$w"' EXIT
cp crates/velc-strtod/src/*.{rs,S} "$w/"
python3 - "$w" <<'PY'
from pathlib import Path
import sys
w = Path(sys.argv[1]); lib = w/'lib.rs'; source = lib.read_text()
old = 'let exact_guard_boundary = exclude_boundary && guard.cmp(&d.shift(1)) == 0;'
assert source.count(old) == 1
lib.write_text(source.replace(old, 'let exact_guard_boundary = false && exclude_boundary && guard.cmp(&d.shift(1)) == 0;'))
# Negative halfway to the minimum subnormal plus 2^-64 of one float ulp.
text = '-'+str(((1<<63)+1)*5**213)+'e-213'
(w/'case.c').write_text('''#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
int main(void) {
    static const char input[] = "'''+text+'''";
    char *end;
    float result = strtof(input, &end);
    uint32_t bits;
    if (*end != 0 || end == input) return 1;
    memcpy(&bits, &result, sizeof bits);
    printf("%08x\\n", bits);
    return 0;
}
''')
PY
PATH="$PWD/tools/with-crates:$PATH" velc-with rustc --crate-name velc_strtod --edition 2024 --crate-type lib \
    -Copt-level=3 -Cpanic=abort -Crelocation-model=pic -Ccodegen-units=1 -Cmetadata=velc --emit=obj \
    --extern "vstd=$VERUS_DIR/libvstd.rlib" -L"dependency=$VERUS_DIR" "$w/standalone.rs" -o "$w/wrong.o"
cc -O2 -std=c11 -Wall -Wextra -Werror -fno-builtin -nostdinc -isystem "$MUSL_PREFIX/include" -c "$w/case.c" -o "$w/case.o"
ld -static -z noexecstack -o "$w/ref" "$MUSL_PREFIX/lib/crt1.o" "$w/case.o" "$MUSL_PREFIX/lib/libc.a"
ld -static -z noexecstack -o "$w/right" target/velc/crt1.o "$w/case.o" target/velc/libvelc.a
ld -static -z noexecstack -o "$w/wrong" target/velc/crt1.o "$w/case.o" "$w/wrong.o" target/velc/libvelc.a
reference=$("$w/ref")
right=$("$w/right")
wrong=$("$w/wrong")
test "$reference" = 80000001
test "$right" = "$reference"
test "$wrong" = 00000000
printf 'PASS exact guard boundary: musl and archived candidate %s, missing equality exclusion %s\n' "$right" "$wrong"
