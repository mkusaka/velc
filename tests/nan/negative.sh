#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
src=crates/velc-bytes/src/scale.rs
opts=(--no-cheating --output-json --crate-name velc_scale --crate-type lib --edition 2024)
for unit in quiet32 quiet64 quiet80;do
    case "$unit" in
        quiet32) pat='s/(0xffu32 << 23) | (1u32 << 22)/(0xffu32 << 23) | 1u32/g' ;;
        quiet64) pat='s/(0x7ffu64 << 52) | (1u64 << 51)/(0x7ffu64 << 52)/g' ;;
        quiet80) pat='s/(1u64 << 63)|(1u64 << 62)/(1u64 << 62)/g' ;;
    esac
    # Verify just the bit proof: the separate const to_bits check can fail with E0080.
    {
        echo '#![no_std]'
        echo 'use vstd::prelude::*; verus! {'
        sed -n -E "/^(pub )?const fn $unit\\(/,/^}/p" "$src"
        echo '}'
    } >"$d/good.rs"
    verus "${opts[@]}" "$d/good.rs" >"$d/good.json"
    sed "$pat" "$d/good.rs" >"$d/bad.rs"
    if cmp -s "$d/good.rs" "$d/bad.rs";then exit 1;fi
    if verus "${opts[@]}" "$d/bad.rs" >"$d/bad.json" 2>"$d/bad.log";then
        echo "NaN mutant verified: $unit" >&2;exit 1
    fi
    python3 -E - "$d" <<'PY'
import json, pathlib, re, sys
d = pathlib.Path(sys.argv[1])
good, bad = (json.loads((d / f'{name}.json').read_text())['verification-results'] for name in ('good', 'bad'))
log = (d / 'bad.log').read_text()
assert good['verified'] and not good['errors']
assert bad['errors'] and 'E0080' not in log, log
assert re.search(r'^error: (?:`bit_vector` assertion|assertion|postcondition)[^\n]*\n\s*--> [^\n]*bad\.rs:\d+:', log, re.M), log
PY
done
echo 'NaN encodings: signaling binary32, infinite binary64 and missing binary80 integer bit rejected'
