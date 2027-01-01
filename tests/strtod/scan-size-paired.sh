#!/usr/bin/env bash
set -euo pipefail
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
if [[ $(uname -m) == x86_64 ]]; then
    source tools/env.sh
    export PATH=$PWD/tools/with-crates:$PATH
    lib=$PWD/target/velc; verus=$VERUS_DIR
else
    lib=$SDK/lib; verus=$VERUS
fi
python3 tests/contracts/table.py --check
for mode in correct wrong; do
    args=()
    [[ $mode == correct ]] || args+=(--wrong)
    python3 tests/contracts/run.py --verus "$verus" --lib "$lib" --jobs 2 --out "$out/$mode" "${args[@]}" scan/scanned_reals
done
if [[ $(uname -m) == x86_64 ]]; then
    bash tests/strtod/full-divisor.sh "$lib"
    bash tests/strtod/compact-plan-check.sh "$lib"
    bash tests/strtod/compact-plan-negative.sh
fi
