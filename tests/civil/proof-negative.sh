#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
tmp=$(mktemp -d);trap 'rm -rf -- "$tmp"' EXIT
src=crates/velc-civil/src/standalone.rs
crates=(python3 tools/crates.py --out "$tmp/crates" --verus "$VERUS_DIR")
"${crates[@]}"
mapfile -t imports < <("${crates[@]}" --imports verus) && wait $!
kind=unneeded-denial
sed '/^    if !(i32::MIN as i64\*31622400/i\    if t == -1 { return None; }' "$src" >"$tmp/$kind.rs"
if cmp -s "$src" "$tmp/$kind.rs";then exit 1;fi
if verus "${imports[@]}" --verify-root --verify-function decompose --crate-name velc_civil --crate-type lib --edition 2024 "$tmp/$kind.rs" >"$tmp/$kind.log" 2>&1;then
    echo "civil mutant verified: $kind" >&2;exit 1
fi
grep -Fq 'postcondition not satisfied' "$tmp/$kind.log" || { cat "$tmp/$kind.log" >&2;exit 1; }
echo 'Civil exact admission proof rejects the unjustified time_t -1 denial'
