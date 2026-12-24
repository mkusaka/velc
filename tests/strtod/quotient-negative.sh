#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-strtod/src/. "$d/"
for fun in halve_word quotient_take;do
    if [[ $fun == halve_word ]]; then
        sed 's/let q=(a>>1)|(rem<<63);/let q=a>>1;/' crates/velc-strtod/src/lib.rs >"$d/lib.rs"
    else
        sed 's/if compare_words(a,n,b,bn)<0 {/if compare_words(a,n,b,bn)<=0 {/' crates/velc-strtod/src/lib.rs >"$d/lib.rs"
    fi
    if cmp -s "$d/lib.rs" crates/velc-strtod/src/lib.rs;then exit 1;fi
    if verus --verify-only-module float_parse --verify-function "$fun" --crate-name velc_strtod --crate-type lib --edition 2024 "$d/standalone.rs" >"$d/proof.log" 2>&1;then
        echo "Incorrect quotient operation passed: $fun" >&2;exit 1
    fi
    grep -Eq 'assertion failed|postcondition not satisfied|requires not satisfied' "$d/proof.log" || { cat "$d/proof.log" >&2;exit 1; }
done
echo 'Quotient iteration proof rejects omitted high-bit carry and skipped exact equality subtraction'
