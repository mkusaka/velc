#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-strtod/src/. "$d/"
for fun in compact_signed_exp compact_binary80_plan;do
    if [[ $fun == compact_signed_exp ]];then
        sed 's/(end,if minus {-v}else{v},true)/(end,v,true)/' crates/velc-strtod/src/lib.rs >"$d/lib.rs"
    else
        sed 's/let scale=exp-digits.fraction;/let scale=exp;/' crates/velc-strtod/src/lib.rs >"$d/lib.rs"
    fi
    if cmp -s "$d/lib.rs" crates/velc-strtod/src/lib.rs;then exit 1;fi
    if verus --verify-only-module float_parse --verify-function "$fun" --crate-name velc_strtod --crate-type lib --edition 2024 "$d/standalone.rs" >"$d/proof.log" 2>&1;then
        echo "Incorrect compact exponent or scale verified: $fun" >&2;exit 1
    fi
    grep -Eq 'assertion failed|postcondition not satisfied|precondition not satisfied' "$d/proof.log" || { cat "$d/proof.log" >&2;exit 1; }
done
echo 'Verified compact exponent and binary80 plan reject a flipped negative exponent and discarded fractional scale'
