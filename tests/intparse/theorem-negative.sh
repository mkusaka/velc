#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
tmp=$(mktemp -d);trap 'rm -rf -- "$tmp"' EXIT
cp -R crates/velc-intparse/src/. "$tmp/"
sed -i "s|\.\./\.\./velc-|$ROOT/crates/velc-|" "$tmp/standalone.rs"
for unit in inclusive-cutoff wrap-after-max;do
    cp crates/velc-intparse/src/scanner.rs "$tmp/scanner.rs"
    if [[ $unit == inclusive-cutoff ]];then
        # INT64_MAX would report ERANGE even though the exact prefix fits.
        sed -i 's/if wide > cap as u128/if wide >= cap as u128/' "$tmp/scanner.rs"
    else
        # 184467440737095516150 has residue 2^64-10, not zero.
        # This mutant preserves all representable-result inputs.
        sed -i 's/let next = prod.wrapping_add(d);/let next = if v == u64::MAX {0} else {prod.wrapping_add(d)};/' "$tmp/scanner.rs"
    fi
    if cmp -s "$tmp/scanner.rs" crates/velc-intparse/src/scanner.rs;then exit 1;fi
    if timeout 40 verus --verify-only-module scanner --verify-function scan --crate-name velc_intparse --crate-type lib --edition 2024 "$tmp/standalone.rs" >"$tmp/$unit.log" 2>&1;then
        echo "scanner mutant accepted: $unit" >&2;exit 1
    fi
    grep -Eq 'assertion failed|invariant not satisfied|postcondition not satisfied' "$tmp/$unit.log" || { cat "$tmp/$unit.log" >&2;exit 1; }
done
echo 'PASS shared integer scanner: inclusive cutoff and overflow-only modular-result mutants rejected'
