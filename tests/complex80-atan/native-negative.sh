#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
cd "$root"; source tools/env.sh; source verification/stage_sources.sh
core=$(realpath "${1:-target/velc}")
work=$(mktemp -d); trap 'rm -r -- "$work"' EXIT
src=$(stage_verifier_sources "$work/closure" x87round)
python3 - "$src/catan80.S" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]); raw=p.read_text()
for old,new in (('fstp\tDWORD PTR 32[rsp]','fstp\tQWORD PTR 32[rsp]'),
                ('fld\tDWORD PTR 16[rsp]','fld\tQWORD PTR 16[rsp]')):
    assert raw.count(old)==1
    raw=raw.replace(old,new)
p.write_text(raw)
PY
"$MUSL_PREFIX/bin/musl-gcc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC \
    -c tests/complex80-atan/limits.c -o "$work/limits.o"
ld -static -z noexecstack "$core/crt1.o" "$work/limits.o" "$core/libvelc.a" -o "$work/positive"
"$work/positive" > "$work/positive.log"
velc-with rustc --crate-name velc_x87round --crate-type lib --edition 2024 -Cpanic=abort \
    -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings \
    --extern "vstd=$VERUS_DIR/libvstd.rlib" -L "dependency=$VERUS_DIR" \
    "$src/standalone.rs" -o "$work/x87round.o"
ld -static -z noexecstack "$core/crt1.o" "$work/limits.o" "$work/x87round.o" \
    "$core/libvelc.a" -o "$work/negative"
set +e
"$work/negative" > "$work/negative.log"
rc=$?
set -e
test "$rc" = 1
test ! -s "$work/negative.log"
echo 'PASS real catanl binary32-lane widening mutation rejected by the native precision witness'
