#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-strtod/src/. "$d/"
for fun in compact_shortcut radix_seed_cells;do
    if [[ $fun == compact_shortcut ]]; then
        sed 's/operation:if delta<0{1}else if delta>0{2}else{0}/operation:if delta<0{2}else if delta>0{2}else{0}/' crates/velc-strtod/src/lib.rs >"$d/lib.rs"
        src=lib.rs
        module=float_parse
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
