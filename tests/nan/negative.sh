#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-scale/src/. "$d/"
src=crates/velc-scale/src/standalone.rs
for unit in quiet32 quiet64 quiet80;do
    case "$unit" in
        quiet32) pat='s/(0xffu32 << 23) | (1u32 << 22)/(0xffu32 << 23) | 1u32/g' ;;
        quiet64) pat='s/(0x7ffu64 << 52) | (1u64 << 51)/(0x7ffu64 << 52)/g' ;;
        quiet80) pat='s/(1u64 << 63)|(1u64 << 62)/(1u64 << 62)/g' ;;
    esac
    sed "$pat" "$src" >"$d/standalone.rs"
    if cmp -s "$src" "$d/standalone.rs";then exit 1;fi
    if verus --verify-root --verify-function "$unit" --crate-name velc_scale --crate-type lib --edition 2024 "$d/standalone.rs" >"$d/$unit.log" 2>&1;then
        echo "NaN mutant verified: $unit" >&2;exit 1
    fi
    grep -Eq 'assertion failed|assertion not satisfied|postcondition not satisfied' "$d/$unit.log" || { cat "$d/$unit.log" >&2;exit 1; }
done
echo 'NaN encodings: signaling binary32, infinite binary64 and missing binary80 integer bit rejected'
