#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cp crates/velc-strtod/src/* "$d/"
for mode in threshold radix; do
    cp crates/velc-strtod/src/lib.rs "$d/"
    python3 - "$d/lib.rs" "$mode" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text()
old,new={'threshold':('p+4*rp-32 < -16573','p+4*rp-32 <= -16573'),
         'radix':('let rp=significant-fraction;','let rp=significant+fraction;')}[sys.argv[2]]
assert s.count(old)==1
p.write_text(s.replace(old,new))
PY
    if verus --output-json --crate-type=lib --edition=2024 --verify-only-module float_parse \
        --compile --emit=obj -o "$d/$mode.o" --verify-function hex_early_underflow "$d/standalone.rs" >"$d/$mode.json" 2>&1; then
        echo "early hex80 $mode mutation unexpectedly verified" >&2
        exit 1
    fi
    grep -q 'postcondition not satisfied' "$d/$mode.json"
    test ! -e "$d/$mode.o"
done
echo 'PASS early hex80 lexical cutoff and radix step mutants rejected before object'

# The reserved x87 PC encoding is never an admitted way to execute the
# native operation, even with all exception masks set.
cp crates/velc-strtod/src/{lib,binary80}.rs "$d/"
python3 - "$d/binary80.rs" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text()
a='matches!(low,0x003f|0x023f|0x033f)'
assert s.count(a)==1
p.write_text(s.replace(a,'matches!(low,0x003f|0x013f|0x023f|0x033f)'))
PY
if verus --output-json --crate-type=lib --edition=2024 --verify-only-module float_parse::binary80 \
    --compile --emit=obj -o "$d/pc.o" --verify-function masked_hex80_pc_word "$d/standalone.rs" >"$d/pc.json" 2>&1; then
    echo 'reserved-PC admission mutation unexpectedly verified' >&2
    exit 1
fi
grep -q 'postcondition not satisfied' "$d/pc.json"
test ! -e "$d/pc.o"
echo 'PASS early hex80 hardware scope rejects reserved precision'
