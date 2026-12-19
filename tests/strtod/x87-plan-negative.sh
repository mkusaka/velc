#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-strtod/src/. "$d/"
sed 's/2=>Result80{mant:J,se:sign_exp(negative,16382) as u64}/2=>Result80{mant:0xc000000000000000,se:sign_exp(negative,16382) as u64}/' crates/velc-strtod/src/binary80.rs >"$d/binary80.rs"
if cmp -s "$d/binary80.rs" crates/velc-strtod/src/binary80.rs;then exit 1;fi
if verus --verify-only-module float_parse::binary80 --verify-function compact_dec_image --crate-name velc_strtod --crate-type lib --edition 2024 "$d/standalone.rs" >"$d/proof.log" 2>&1;then
    echo 'Incorrect x87 halfway operand passed the live compact plan proof' >&2;exit 1
fi
grep -Fq 'postcondition not satisfied' "$d/proof.log" || { cat "$d/proof.log" >&2;exit 1; }
echo 'Compact x87 operand theorem rejects encoding a half-tail as three quarters'
