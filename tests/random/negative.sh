#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
s=crates/velc-random/src/standalone.rs
# Check the control and seal imports through the same locked wrapper, outside the mutant timeout.
verus --verify-root --verify-function seed_image --crate-type lib --edition 2024 "$s"
for unit in seed_image ring_update saved_header; do
    case "$unit" in
      seed_image) sed 's/out\[i\]=next;/out[i]=0;/' "$s" >"$d/mutation.rs" ;;
      ring_update) sed 's/if j+1==n {0}else{j+1}/if j+1==n {1}else{j+1}/' "$s" >"$d/mutation.rs" ;;
      saved_header) sed 's/^    pack(n,i,j)$/    pack(n,j,i)/' "$s" >"$d/mutation.rs" ;;
    esac
    if cmp -s "$s" "$d/mutation.rs"; then echo "mutation not applied: $unit" >&2; exit 1; fi
    if timeout 20 verus --verify-root --verify-function "$unit" --crate-type lib --edition 2024 "$d/mutation.rs" >"$d/log" 2>&1; then
        echo "mutant verified: $unit" >&2; exit 1
    fi
    grep -Eq 'invariant not satisfied|postcondition not satisfied|assertion failed' "$d/log" || { cat "$d/log" >&2; exit 1; }
done
echo 'BSD random: seed image, cursor distance and saved-header mutations rejected'
