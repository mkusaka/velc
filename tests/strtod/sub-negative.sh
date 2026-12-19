#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-strtod/src/. "$d/"
sed 's/subtract_word(a,b,borrow);/subtract_word(a,b,false);/' crates/velc-strtod/src/lib.rs >"$d/lib.rs"
if cmp -s "$d/lib.rs" crates/velc-strtod/src/lib.rs;then exit 1;fi
if verus --verify-only-module float_parse --verify-function subtract_and_trim --crate-name velc_strtod --crate-type lib --edition 2024 "$d/standalone.rs" >"$d/proof.log" 2>&1;then
    echo 'Lost incoming borrow passed multiword proof' >&2;exit 1
fi
grep -Fq 'requires not satisfied' "$d/proof.log" || { cat "$d/proof.log" >&2;exit 1; }
echo 'Finite decimal subtraction proof rejects ignored incoming borrow'
