#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
src=crates/velc-bytes/src/scale.rs
opts=(--no-cheating --output-json --crate-name velc_scale --crate-type lib --edition 2024)
for unit in quiet32 quiet64 quiet80;do
    case "$unit" in
        quiet32) old='(0xffu32 << 23) | (1u32 << 22)'; new='(0xffu32 << 23) | 1u32' ;;
        quiet64) old='(0x7ffu64 << 52) | (1u64 << 51)'; new='(0x7ffu64 << 52)' ;;
        quiet80) old='(1u64 << 63)|(1u64 << 62)'; new='(1u64 << 62)' ;;
    esac
    # Verify just the bit proof: the separate const to_bits check can fail with E0080.
    {
        echo '#![no_std]'
        echo 'use vstd::prelude::*; verus! {'
        sed -n -E "/^(pub )?const fn $unit\\(/,/^}/p" "$src"
        echo '}'
    } >"$d/good.rs"
    verus "${opts[@]}" "$d/good.rs" >"$d/good.json"
    python3 -E - "$d" "$old" "$new" <<'PY'
import pathlib, re, sys
d, old, new = pathlib.Path(sys.argv[1]), sys.argv[2], sys.argv[3]
good = (d / 'good.rs').read_text()
if good.count(old) != 2 or not re.search(r'^ *let ([rm])=' + re.escape(old) +
        r';.*?\n *by\(bit_vector\) requires \1==' + re.escape(old) + ';', good, re.M | re.S):
    sys.exit('expected one assignment and its proof premise')
(d / 'bad.rs').write_text(good.replace(old, new))
PY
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
