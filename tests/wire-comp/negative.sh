#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-net/src/. "$d/"
sed -i "s|\.\./\.\./velc-caller|$ROOT/crates/velc-caller|" "$d/standalone.rs"
src=crates/velc-net/src/wire_comp.rs
for unit in extent label_equal append_hint;do
    case "$unit" in
      extent) expr='s/if space<required/if space<=required/';;
      label_equal) expr='s/if x!=y {return false;}/if x!=y {return true;}/';;
      append_hint) expr='s/slots-used>1/slots-used>=1/';;
    esac
    sed "$expr" "$src" >"$d/wire_comp.rs"
    if cmp -s "$src" "$d/wire_comp.rs";then exit 1;fi
    if verus --verify-only-module wire_comp --verify-function "$unit" --crate-name velc_net --crate-type lib --edition 2024 "$d/standalone.rs" >"$d/$unit.log" 2>&1;then
        echo "mutant verified: $unit" >&2;exit 1
    fi
    grep -Fq 'postcondition not satisfied' "$d/$unit.log" || { cat "$d/$unit.log" >&2;exit 1; }
done
echo 'Wire compression proofs reject an exact-fit refusal, false label match and missing hint terminator reserve'
