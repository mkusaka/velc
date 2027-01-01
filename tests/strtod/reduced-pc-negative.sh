#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-strtod/src/. "$d/"
for fun in normalize80 radix_seed_cells;do
    if [[ $fun == normalize80 ]]; then
        sed 's/Decimal80::Short(first, power, 1)/Decimal80::Short(first, power, 2)/' crates/velc-strtod/src/ring_words.rs >"$d/ring_words.rs"
        src=ring_words.rs
        module=limbs::words
    else
        sed 's/(h as u32,m as u32,l as u32)/(h as u32,l as u32,m as u32)/' crates/velc-strtod/src/binary80.rs >"$d/binary80.rs"
        src=binary80.rs
        module=float_parse::binary80
    fi
    if cmp -s "$d/$src" "crates/velc-strtod/src/$src";then exit 1;fi
    if verus --verify-only-module "$module" --verify-function "$fun" --crate-name velc_strtod --crate-type lib --edition 2024 "$d/standalone.rs" >"$d/proof.log" 2>&1;then
        echo "Incorrect reduced-PC operation verified: $fun" >&2;exit 1
    fi
    grep -Eq 'assertion failed|postcondition not satisfied|precondition not satisfied' "$d/proof.log" || { cat "$d/proof.log" >&2;exit 1; }
done
echo 'Exact reduced-PC operands reject swapping radix cells or multiplying a negative decimal power'
