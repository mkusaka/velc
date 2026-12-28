#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
printf '#![no_std]\npub mod scale;\n' >"$d/binary.rs"
# quiet80 by itself: its unit needs the crate velc-bytes.
{ printf '#![no_std]\nuse vstd::prelude::*;\nverus! {\n'
  sed -n '/^const fn quiet80()/,/^}$/p' crates/velc-scale/src/standalone.rs
  echo '}'; } >"$d/x87.rs"
grep -q 'fn quiet80' "$d/x87.rs"
cp "$d/x87.rs" "$d/x87-original.rs"
for unit in quiet32 quiet64 quiet80;do
    root=binary file=scale src=crates/velc-bytes/src/scale.rs only=(--verify-only-module scale)
    case "$unit" in
        quiet32) pat='s/(0xffu32 << 23) | (1u32 << 22)/(0xffu32 << 23) | 1u32/g' ;;
        quiet64) pat='s/(0x7ffu64 << 52) | (1u64 << 51)/(0x7ffu64 << 52)/g' ;;
        quiet80) pat='s/(1u64 << 63)|(1u64 << 62)/(1u64 << 62)/g'
            root=x87 file=x87 src=$d/x87-original.rs only=(--verify-root) ;;
    esac
    sed "$pat" "$src" >"$d/$file.rs"
    if cmp -s "$src" "$d/$file.rs";then exit 1;fi
    if verus "${only[@]}" --verify-function "$unit" --crate-name velc_scale --crate-type lib --edition 2024 "$d/$root.rs" >"$d/$unit.log" 2>&1;then
        echo "NaN mutant verified: $unit" >&2;exit 1
    fi
    grep -Eq 'assertion failed|assertion not satisfied|postcondition not satisfied' "$d/$unit.log" || { cat "$d/$unit.log" >&2;exit 1; }
done
echo 'NaN encodings: signaling binary32, infinite binary64 and missing binary80 integer bit rejected'
