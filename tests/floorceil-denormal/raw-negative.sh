#!/usr/bin/env bash
set -euo pipefail
root=$(realpath "${1:?source tree with floor/ceil implementation}")
native=$(realpath "${2:?owned build dir}")
own=$(cd "$(dirname "$0")" && pwd)
cd "$root";source tools/env.sh
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
source verification/stage_sources.sh
stage_verifier_sources "$d/src" ffi >/dev/null
p="$d/src/crates/velc-math/src/rounding.rs"
python3 - "$p" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text()
a=s.index("fn floor_ceil64(");z=s.index('\n#[cfg_attr',a)
x=s[a:z];key='            return x;'
assert x.count(key)==1
p.write_text(s[:a]+x.replace(key,'            return f64::from_bits(bits & (1u64 << 63));')+s[z:])
PY
cc="$MUSL_PREFIX/bin/musl-gcc"
"$cc" -O2 -fno-builtin -fPIC -Wall -Wextra -Werror -c "$own/raw-daz.c" -o "$d/test.o"
"$cc" -static "$d/test.o" -o "$d/ref"
"$d/ref"
ld -static -z noexecstack "$native/crt1.o" "$d/test.o" "$native/libvelc.a" -o "$d/actual"
"$d/actual"
cp "$native/libvelc-units.a" "$d/libvelc.a"
velc-with rustc --crate-name velc --crate-type lib --emit obj --edition 2021 -Ccodegen-units=1 -Copt-level=3 -Cpanic=abort -Crelocation-model=pic -Ctarget-cpu=x86-64 -Cforce-unwind-tables=no --extern "vstd=$VERUS_DIR/libvstd.rlib" -L "dependency=$VERUS_DIR" "$d/src/crates/velc-ffi/src/lib.rs" -o "$d/velc.o"
(cd "$d";ar rcsD libvelc.a velc.o)
ld -static -z noexecstack "$native/crt1.o" "$d/test.o" "$d/libvelc.a" -o "$d/mutant"
if "$d/mutant" >"$d/mutant.log";then exit 1;fi
grep -F 'input=0000000000000001 result=0000000000000000' "$d/mutant.log"
echo 'PASS floor/ceil native signed-zero mutation rejected'
