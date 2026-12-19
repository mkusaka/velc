#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
source_path=crates/velc-rng/src/standalone.rs
i=0
for mutation in 's/+ c as u128) %/+ 0u128) %/' 's/+ x \* 16$/+ x * 8/' 's/low as u64 \* 0x10000 + 0x330e/low as u64 * 0x10000 + 0x330f/'; do
    i=$((i+1))
    sed "$mutation" "$source_path" >"$tmp/mutant.rs"
    ! cmp -s "$source_path" "$tmp/mutant.rs"
    if verus --no-cheating --crate-type lib --edition 2024 --crate-name velc_rng "$tmp/mutant.rs" >"$tmp/$i.log" 2>&1; then
        echo "LCG48 mutant $i escaped" >&2; exit 1
    fi
    grep -q 'postcondition not satisfied' "$tmp/$i.log"
done
printf 'LCG48: transition, dyad encoding and seed word mutants rejected.\n'
