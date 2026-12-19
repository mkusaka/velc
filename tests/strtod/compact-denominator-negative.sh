#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-strtod/src/. "$d/"
sed 's/let power=if scale<0 {(-scale) as u32}else{0};/let power=if scale<0 {(-scale-1) as u32}else{0};/' crates/velc-strtod/src/lib.rs >"$d/lib.rs"
if cmp -s "$d/lib.rs" crates/velc-strtod/src/lib.rs;then exit 1;fi
if verus --verify-only-module float_parse --verify-function compact_pow5 --crate-name velc_strtod --crate-type lib --edition 2024 "$d/standalone.rs" >"$d/proof.log" 2>&1;then
    echo 'A missing decimal denominator factor passed the proof' >&2;exit 1
fi
grep -Fq 'postcondition not satisfied' "$d/proof.log" || { cat "$d/proof.log" >&2;exit 1; }
echo 'Compact denominator proof rejects omission of one factor of five'
