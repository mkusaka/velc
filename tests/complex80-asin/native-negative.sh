#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"; source verification/stage_sources.sh
core=$(realpath "${1:-target/velc}")
work=$(mktemp -d); trap 'rm -r -- "$work"' EXIT
src=$(stage_verifier_sources "$work/closure" x87round)
python3 - "$src/casin80.S" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]); text=p.read_text()
old='\tcall\tcasinl@PLT\n\tadd\trsp, 40\n\tfchs\n\tfxch\tst(1)\n'
assert text.count(old)==1
p.write_text(text.replace(old,old.replace('\tfchs\n','')))
PY
"$MUSL_PREFIX/bin/musl-gcc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC \
  -c tests/complex80-asin/lip.c -o "$work/lip.o"
"$MUSL_PREFIX/bin/musl-gcc" -static -no-pie "$work/lip.o" -o "$work/reference"
ld -static -z noexecstack "$core/crt1.o" "$work/lip.o" "$core/libvelc.a" -o "$work/positive"
"$work/reference"
"$work/positive"
velc-with rustc --crate-name velc_x87round --crate-type lib --edition 2024 -Cpanic=abort \
  -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings \
  --extern "vstd=$VERUS_DIR/libvstd.rlib" -L "dependency=$VERUS_DIR" \
  "$src/standalone.rs" -o "$work/x87round.o"
ld -static -z noexecstack "$core/crt1.o" "$work/lip.o" "$work/x87round.o" \
  "$core/libvelc.a" -o "$work/negative"
set +e
"$work/negative"
rc=$?
set -e
test "$rc" = 1
echo 'PASS native casinhl complex return rotation mutation rejected'
