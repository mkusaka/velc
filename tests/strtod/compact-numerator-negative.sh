#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-strtod/src/. "$d/"
for fun in compact_prefix compact_scale_numerator;do
    if [[ $fun == compact_prefix ]];then
        sed 's/append_words(dst,r.used,10,v as u64)/append_words(dst,r.used,10,(v as u64+1)%10)/' crates/velc-strtod/src/lib.rs >"$d/lib.rs"
    else
        sed 's/    let p=scale as u32;/    let p=(scale-1) as u32;/' crates/velc-strtod/src/lib.rs >"$d/lib.rs"
    fi
    if cmp -s "$d/lib.rs" crates/velc-strtod/src/lib.rs;then exit 1;fi
    if verus --verify-only-module float_parse --verify-function "$fun" --crate-name velc_strtod --crate-type lib --edition 2024 "$d/standalone.rs" >"$d/proof.log" 2>&1;then
        echo "Faulty compact numerator verified: $fun" >&2;exit 1
    fi
    grep -Eq 'assertion failed|postcondition not satisfied|precondition not satisfied|invariant not satisfied' "$d/proof.log" || { cat "$d/proof.log" >&2;exit 1; }
done
echo 'Compact numerator proofs reject wrong digit accumulation and an omitted power of five'
