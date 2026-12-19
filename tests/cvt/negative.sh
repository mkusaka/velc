#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-stdio/src/. "$d/"
src=crates/velc-stdio/src/compat_cvt.rs
for kind in zero_start digit_pos significant;do
    case "$kind" in
        zero_start) pat='s/(14-if n>14/(13-if n>14/' ;;
        digit_pos) pat='s/start+k+if k==0 {0}else{1}/start+k+if k==0 {0}else{2}/' ;;
        significant) pat='s/if n>=1 \&\& n<=16 {n}else{15}/if n>=1 \&\& n<=15 {n}else{15}/' ;;
    esac
    sed "$pat" "$src" >"$d/compat_cvt.rs"
    if cmp -s "$src" "$d/compat_cvt.rs";then exit 1;fi
    if verus --verify-only-module compat_cvt --verify-function "$kind" --crate-name velc_stdio --crate-type lib --edition 2024 "$d/standalone.rs" >"$d/$kind.log" 2>&1;then
        echo "decimal mutant verified: $kind" >&2;exit 1
    fi
    grep -Eq 'postcondition not satisfied|possible arithmetic underflow/overflow' "$d/$kind.log" || { cat "$d/$kind.log" >&2;exit 1; }
done
echo 'Decimal compatibility proofs reject incorrect zero suffix, mantissa cursor and precision limit'
