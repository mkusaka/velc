#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
C=$(realpath "${1:-target/velc}")
W=$(mktemp -d);trap 'rm -rf -- "$W"' EXIT
source verification/stage_sources.sh
src=$(stage_verifier_sources "$W/closure" x87round)
python3 - "$src/complex80-compat.S" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text()
a="    call ctanhl\n    add rsp,40\n    fchs\n    fxch st(1)\n    ret\n.size ctanl"
assert s.count(a)==1
p.write_text(s.replace(a,a.replace("    fchs\n","")))
PY
velc-with rustc --crate-name velc_x87round --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 \
    -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings \
    --extern "vstd=$VERUS_DIR/libvstd.rlib" -L "dependency=$VERUS_DIR" "$src/standalone.rs" -o "$W/x87round.o"
cp "$C/x87round.o" "$W/original.o"
if cmp -s "$W/original.o" "$W/x87round.o";then echo 'native mutation did not change object' >&2;exit 1;fi
cp "$C/libvelc-units.a" "$W/libvelc.a"
ar rD "$W/libvelc.a" "$W/x87round.o"
"$MUSL_PREFIX/bin/musl-gcc" -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c tests/complex80-tan/limits.c -o "$W/limits.o"
ld -static -z noexecstack -o "$W/control" "$C/crt1.o" "$W/limits.o" "$C/libvelc.a"
"$W/control" > "$W/control.log"
grep -Fq 'retain negative imaginary zero' "$W/control.log"
ld -static -z noexecstack -o "$W/changed" "$C/crt1.o" "$W/limits.o" "$W/libvelc.a"
rc=0
"$W/changed" > "$W/rejected.log" || rc=$?
test "$rc" -eq 2
test ! -s "$W/rejected.log"
echo 'PASS complex80 tangent sign-rotation mutation loses the required negative zero'
