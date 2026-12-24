#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-strtod/src/. "$d/"
for fun in word_width divide_small_words;do
    if [[ $fun == word_width ]]; then
        sed 's/^    64-zeros$/    if zeros<64 {63-zeros}else{0}/' crates/velc-strtod/src/lib.rs >"$d/lib.rs"
    else
        sed 's/let k=aw-bw;/let k=aw-bw-1;/' crates/velc-strtod/src/lib.rs >"$d/lib.rs"
    fi
    if cmp -s "$d/lib.rs" crates/velc-strtod/src/lib.rs;then exit 1;fi
    if verus --verify-only-module float_parse --verify-function "$fun" --crate-name velc_strtod --crate-type lib --edition 2024 "$d/standalone.rs" >"$d/proof.log" 2>&1;then
        echo "Invalid bit length or quotient index passed: $fun" >&2;exit 1
    fi
    grep -Eq 'assertion failed|postcondition not satisfied|precondition not satisfied' "$d/proof.log" || { cat "$d/proof.log" >&2;exit 1; }
done
echo 'Bit-length and composed quotient proofs reject dropping one significant bit or starting one position too low'
