#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}");d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
opts=(--cfg velc_protected_local --crate-name velc_loader --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -Dwarnings crates/velc-loader/src/standalone.rs)
verus --output-json --compile "${opts[@]}" -o "$d/loader.o" >"$d/proof"
python3 -c 'import json,sys;x=json.load(open(sys.argv[1]))["verification-results"];assert x["errors"]==0 and x["verified"]>=156' "$d/proof"
extern=(--extern "vstd=$VERUS_DIR/libvstd.rlib" -L "dependency=$VERUS_DIR")
rustc "${opts[@]}" "${extern[@]}" -o "$d/ordinary.o";cmp "$d/loader.o" "$d/ordinary.o"
clippy-driver "${opts[@]}" "${extern[@]}" -o "$d/clippy.o"
ld -shared -e _dlstart -Bsymbolic-functions -z defs -z now -z relro -z text -z noexecstack --hash-style=both --build-id=sha1 -o "$d/libc.so" "$core/entry.o" "$d/loader.o" --whole-archive "$core/libvelc.a" --no-whole-archive
test -z "$(nm -D --undefined-only "$d/libc.so")";readelf -dW "$d/libc.so">"$d/dynamic";! grep -q NEEDED "$d/dynamic"
bash tests/protected-functions/check.sh "$core" "$d/libc.so"
echo 'PASS opt-in protected owner: distinct linker policy verified and ordinary object byte-identical'
