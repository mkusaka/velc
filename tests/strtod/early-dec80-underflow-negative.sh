#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cp crates/velc-strtod/src/* "$d/"
python3 - "$d/binary80.rs" <<'PY'
import pathlib,sys
p=pathlib.Path(sys.argv[1]);s=p.read_text()
a="if dpos < -16573 && digits>0 && digits<=320"
assert s.count(a)==1
p.write_text(s.replace(a,"if dpos <= -16573 && digits>0 && digits<=320"))
PY
if verus --output-json --crate-type=lib --edition=2024 --verify-only-module float_parse::binary80 \
    --compile --emit=obj -o "$d/scope.o" --verify-function early_dec80_underflow "$d/standalone.rs" >"$d/proof.json" 2>&1; then
    echo 'early-underflow threshold mutation unexpectedly verified' >&2
    exit 1
fi
grep -q 'postcondition not satisfied' "$d/proof.json"
test ! -e "$d/scope.o"
cp crates/velc-strtod/src/binary80.rs "$d/"
python3 - "$d/binary80.rs" <<'PY'
import pathlib,sys
p=pathlib.Path(sys.argv[1]);s=p.read_text()
a="Result80{mant:J,se:1}))"
assert s.count(a)==1
p.write_text(s.replace(a,"Result80{mant:J,se:2}))"))
PY
if verus --output-json --crate-type=lib --edition=2024 --verify-only-module float_parse::binary80 \
    --compile --emit=obj -o "$d/image.o" --verify-function early_dec80_underflow "$d/standalone.rs" >"$d/image.json" 2>&1; then
    echo 'incorrect min-normal operand unexpectedly verified' >&2
    exit 1
fi
grep -q 'postcondition not satisfied' "$d/image.json"
test ! -e "$d/image.o"
echo 'PASS early binary80 underflow scope and min-normal operand mutations rejected before object'

# Decimal PC64 needs all six exception masks before taking the native
# tiny product; clearing one mask must not accidentally preserve admission.
cp crates/velc-strtod/src/binary80.rs "$d/"
python3 - "$d/binary80.rs" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text()
a='masked_reduced_pc_word(cw) || full'
assert s.count(a)==1
p.write_text(s.replace(a,'masked_reduced_pc_word(cw) || full || (cw & 0x033f)==0x033e'))
PY
if verus --output-json --crate-type=lib --edition=2024 --verify-only-module float_parse::binary80 \
    --compile --emit=obj -o "$d/mask.o" --verify-function masked_dec80_underflow_pc_word "$d/standalone.rs" >"$d/mask.json" 2>&1; then
    echo 'unmasked full-PC decimal mutation unexpectedly verified' >&2
    exit 1
fi
grep -q 'postcondition not satisfied' "$d/mask.json"
test ! -e "$d/mask.o"
echo 'PASS early decimal full-PC requires all exception masks'
