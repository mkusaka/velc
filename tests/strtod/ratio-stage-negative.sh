#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-strtod/src/. "$d/"
for fun in ratio_floor_words reference80_cells;do
    if [[ $fun == ratio_floor_words ]];then
        sed 's/let below=compare_words(n,nn,\&tmp,sz)<0;/let below=compare_words(n,nn,\&tmp,sz)<=0;/' crates/velc-strtod/src/lib.rs >"$d/lib.rs"
    else
        sed 's/let shift=63-floor;/let shift=62-floor;/' crates/velc-strtod/src/lib.rs >"$d/lib.rs"
    fi
    if cmp -s "$d/lib.rs" crates/velc-strtod/src/lib.rs;then exit 1;fi
    if verus --verify-only-module float_parse --verify-function "$fun" --crate-name velc_strtod --crate-type lib --edition 2024 "$d/standalone.rs" >"$d/proof.log" 2>&1;then
        echo "Incorrect ratio or significand staging verified: $fun" >&2;exit 1
    fi
    grep -Eq 'assertion failed|postcondition not satisfied|precondition not satisfied' "$d/proof.log" || { cat "$d/proof.log" >&2;exit 1; }
done
echo 'Exact exponent and binary80 staged quotient proofs reject false deficiency and one-bit short normalization'
