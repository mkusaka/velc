#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
core=$(realpath "${1:-target/velc}")
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-strtod/src/. "$d/"
python3 - "$d/binary80_ring.S" <<'PY'
from pathlib import Path
import sys
p = Path(sys.argv[1]); source = p.read_text()
half = '.long 0,0x3e800000,0x3f000000,0x3f400000'
assert source.count(half) == 1
p.write_text(source.replace(half, half.replace('0x3f000000', '0x3f400000')))
PY
velc-with rustc --crate-name velc_strtod --edition 2024 --crate-type lib \
    -Copt-level=3 -Cpanic=abort -Crelocation-model=pic -Ccodegen-units=1 -Cmetadata=velc \
    --extern "vstd=$VERUS_DIR/libvstd.rlib" -L"dependency=$VERUS_DIR" --emit=obj \
    "$d/standalone.rs" -o "$d/wrong.o"
cc -nostdinc -isystem abi/musl/include -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC \
    -c tests/strtod/x87-half-tail.c -o "$d/test.o"
ld -static -z noexecstack -o "$d/clean" "$core/crt1.o" "$d/test.o" "$core/libvelc.a"
ld -static -z noexecstack -o "$d/wrong" "$core/crt1.o" "$d/test.o" "$d/wrong.o" "$core/libvelc.a"
"$d/clean"
status=0
"$d/wrong" >"$d/log" || status=$?
[[ $status == 4 && $(<"$d/log") == 'x87 half-tail: 3fff:8000000000000001' ]]
echo 'PASS native binary80 half-tail: even at PC64 nearest; three-quarters mutation rejected'
