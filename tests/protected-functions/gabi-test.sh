#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}");d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
opts=(--cfg velc_protected_local --crate-name velc_ldso --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 -Cmetadata=velc --emit obj -Dwarnings crates/velc-ldso/src/standalone.rs)
verus --output-json --compile "${opts[@]}" -o "$d/ldso.o" >"$d/proof"
python3 verification/static.py ldso "$d/proof"
extern=(--extern "vstd=$VERUS_DIR/libvstd.rlib" -L "dependency=$VERUS_DIR")
velc-with rustc "${opts[@]}" "${extern[@]}" -o "$d/ordinary.o";cmp "$d/ldso.o" "$d/ordinary.o"
velc-with clippy-driver "${opts[@]}" "${extern[@]}" -o "$d/clippy.o"
echo '{ local: _R*; _ZN*; };' >"$d/private.map"
ld -shared -e _dlstart --dynamic-list=crates/velc-ldso/src/dynamic.list --version-script="$d/private.map" -z defs -z now -z relro -z text -z noexecstack --hash-style=both --build-id=sha1 -o "$d/libc.so" "$d/ldso.o" --whole-archive "$core/libvelc-units.a" --no-whole-archive
test -z "$(nm -D --undefined-only "$d/libc.so")";readelf -dW "$d/libc.so">"$d/dynamic";! grep -q NEEDED "$d/dynamic"
bash tests/protected-functions/check.sh "$core" "$d/libc.so"
echo 'PASS opt-in protected owner: distinct linker policy verified and ordinary object byte-identical'
