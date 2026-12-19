#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
mkdir -p "$ROOT/target"
scratch=$(mktemp -d "$ROOT/target/dependency-proof-XXXXXXXX")
trap 'rm -rf -- "$scratch"' EXIT
cp -R "$ROOT/crates/velc-loader/src/." "$scratch/"
# Contradict the basename postcondition in this disposable proof-only
# copy. Never produce or run an executable from the invalid variant.
sed -i 's/^{b==45 || b==46 || b==95 || 48<=b/{b==45 || b==46 || b==95 || b==47 || 48<=b/' "$scratch/tables.rs"
! cmp -s "$ROOT/crates/velc-loader/src/tables.rs" "$scratch/tables.rs"
if verus --output-json --compile --crate-name velc_loader --crate-type lib --edition 2024 \
    -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj \
    "$scratch/standalone.rs" -o "$scratch/loader.o" >"$scratch/report.json" 2>"$scratch/error"; then
    echo 'proof accepted forbidden basename byte' >&2
    exit 1
fi
test ! -e "$scratch/loader.o"
grep -Fq 'postcondition not satisfied' "$scratch/error"
grep -Fq 'tables.rs' "$scratch/error"
echo 'PASS dependency basename intentional proof failure, no emitted object'
# Corrupt the actual computed next link but keep the capacity gate intact.
cp "$ROOT/crates/velc-loader/src/tables.rs" "$scratch/tables.rs"
sed -i 's/Some(n+i+1)/Some(n+i)/' "$scratch/plugins.rs"
! cmp -s "$ROOT/crates/velc-loader/src/plugins.rs" "$scratch/plugins.rs"
if verus --output-json --compile --crate-name velc_loader --crate-type lib --edition 2024 -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj "$scratch/standalone.rs" -o "$scratch/incorrect.o" >"$scratch/incorrect.json" 2>"$scratch/incorrect.log"; then exit 1; fi
test ! -e "$scratch/incorrect.o"; grep -q 'postcondition not satisfied' "$scratch/incorrect.log"
grep -q 'plugins.rs' "$scratch/incorrect.log"
echo 'PASS linear publication index intentional proof failure, no emitted object'
