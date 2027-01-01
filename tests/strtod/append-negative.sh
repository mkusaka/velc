#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-strtod/src/. "$d/"
sed 's/if carry!=0 \&\& used<words.len() {/if false \&\& carry!=0 \&\& used<words.len() {/' crates/velc-strtod/src/lib.rs >"$d/lib.rs"
if cmp -s "crates/velc-strtod/src/lib.rs" "$d/lib.rs";then exit 1;fi
if verus --verify-only-module float_parse --verify-function append_words --crate-name velc_strtod --crate-type lib --edition 2024 "$d/standalone.rs" >"$d/proof.log" 2>&1;then
    echo 'Mantissa dropped final carry was verified' >&2;exit 1
fi
grep -Fq 'postcondition not satisfied' "$d/proof.log" || { cat "$d/proof.log" >&2;exit 1; }
echo 'Mantissa append exact-value proof rejects dropping an admitted carry'
