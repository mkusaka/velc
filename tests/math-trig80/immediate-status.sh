#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.."; source tools/env.sh
c=$(realpath "${1:-target/velc}")
parent=${2:-target/tests/math-trig80}; mkdir -p "$parent"
d=$(mktemp -d "$parent/status-XXXXXXXX"); d=$(realpath "$d")
trap 'rm -rf -- "$d"' EXIT
cc="$MUSL_PREFIX/bin/musl-gcc"
"$cc" -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -DIMMEDIATE_X87 -c tests/math-trig80/strict.c -o "$d/strict.o"
"$cc" -fPIC -c tests/math-trig80/capture.S -o "$d/capture.o"
"$cc" -static -no-pie "$d/strict.o" "$d/capture.o" -o "$d/ref"
ld -static -z noexecstack "$c/crt1.o" "$d/strict.o" "$d/capture.o" "$c/libvelc.a" -o "$d/native"
"$cc" -pie -Wl,--dynamic-linker,"$d/provider" "$d/strict.o" "$d/capture.o" -o "$d/pie"
timeout 45 "$d/ref" | gzip -1 >"$d/ref.gz"
test "$(gzip -dc "$d/ref.gz" | wc -c)" -eq $((792000*32))
timeout 45 "$d/native" | cmp - <(gzip -dc "$d/ref.gz")
ln -sfn "$MUSL_SO" "$d/provider"
timeout 45 "$d/pie" | cmp - <(gzip -dc "$d/ref.gz")
ln -sfn "$c/libc.so" "$d/provider"
timeout 45 "$d/pie" | cmp - <(gzip -dc "$d/ref.gz")
echo 'PASS trig80 immediate x87 C1 status before scalar result stores: 792000 rows each'
gzip -dc "$d/ref.gz" | sha256sum

# Leave x87 register cleanup after the final rounded add. This looks
# algebraically identical and retains the same checked logic, but the
# cleanup resets C1 before the caller is able to observe it.
cp -R crates/velc-c/src/trig80 "$d/"
cp crates/velc-c/src/trig80.rs "$d/entries.rs"
cp crates/velc-math/src/trig80.rs "$d/"
printf '#![no_std]\nextern crate self as velc_math;\nmod trig80;\nmod entries;\n' >"$d/standalone.rs"
python3 - "$d/trig80/kernels.S" <<'PY'
import sys
from pathlib import Path
p=Path(sys.argv[1]); s=p.read_text()
old="    fstp st(2)\n    fstp st(0)\n    faddp st(1),st(0)\n    ret"
assert s.count(old)==1
p.write_text(s.replace(old,"    fadd st(0),st(3)\n    fstp st(3)\n    fstp st(0)\n    fstp st(0)\n    ret",1))
PY
verus --compile --crate-name velc_trig80 --crate-type lib --edition 2024 -Cpanic=abort \
    -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -o "$d/mutant.o" "$d/standalone.rs"
ld -static -z noexecstack "$c/crt1.o" "$d/strict.o" "$d/capture.o" "$d/mutant.o" "$c/libvelc.a" -o "$d/mutant"
timeout 45 "$d/mutant" | gzip -1 >"$d/mutant.gz"
test "$(gzip -dc "$d/mutant.gz" | wc -c)" -eq $((792000*32))
python3 - "$d/ref.gz" "$d/mutant.gz" <<'PY'
import gzip,sys
from struct import Struct
row=Struct('<QQHHHHII')
bad=0
with gzip.open(sys.argv[1],'rb') as a,gzip.open(sys.argv[2],'rb') as b:
    while first:=a.read(row.size):
        x,y=row.unpack(first),row.unpack(b.read(row.size))
        if x!=y:
            assert x[:4]==y[:4] and x[5:]==y[5:]
            assert x[4]^y[4]==0x200
            bad+=1
assert bad>0
print(f'PASS trig80 cleanup-after-rounding native negative: {bad} C1-only differences')
PY
