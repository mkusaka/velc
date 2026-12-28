#!/usr/bin/env bash
# Breaks verified helpers one at a time; Verus must refuse each of them.
# Usage: negative.sh DIRECTORY_WITH_VERUS
set -euo pipefail
verus=$(realpath "${1:?directory with verus and z3}")
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../../.." && pwd)
dir=$(mktemp -d)
trap 'rm -rf -- "$dir"' EXIT
export VERUS_Z3_PATH=$verus/z3
check() {
    local module=$1 function=$2 from=$3 to=$4
    rm -rf "$dir/crates"
    mkdir -p "$dir/crates/velc-mb/src"
    cp -R "$root/crates/velc-regex" "$dir/crates/"
    cp "$root/crates/velc-mb/src/translate.rs" "$dir/crates/velc-mb/src/"
    python3 - "$dir/crates/velc-regex/src/$module.rs" "$from" "$to" <<'PY'
import pathlib, sys
path, old, new = pathlib.Path(sys.argv[1]), *sys.argv[2:]
text = path.read_text()
assert text.count(old) == 1, old
path.write_text(text.replace(old, new))
PY
    if VERUS_DIR=$verus "$root/tools/with-crates/verus" --verify-only-module "$module" --verify-function "$function" --crate-name velc_regex \
        --crate-type lib --edition 2024 "$dir/crates/velc-regex/src/standalone.rs" >"$dir/log" 2>&1; then
        echo "accepted a wrong $module::$function" >&2
        exit 1
    fi
    grep -Fq 'postcondition not satisfied' "$dir/log" || { cat "$dir/log" >&2; exit 1; }
}
check bounds grown 'new < need { need }' 'new < need { new }'
check bounds gap 'min - 1)), max + 1)' 'min)), max + 1)'
check bounds wins 'x > y } else { x < y }' 'x > y } else { x > y }'
check bounds char_advance 'Some(p + w as usize)' 'Some(p)'
check capture finish 'Some(Span{so:start.so,eo:o as isize})' 'Some(Span{so:start.so,eo:start.so})'
check bounds window 'Some(p + k)' 'Some(p)'
check capture at_boundary '!(128..=191).contains(&b)' '(128..=191).contains(&b)'
check capture slot 'Some(&s)=>s,None=>ABSENT' 'Some(&s)=>s,None=>Span{so:0,eo:0}'
echo '8 wrong helpers refused'
