#!/usr/bin/env bash
set -euo pipefail
source tools/env.sh
export PATH=$PWD/tools/with-crates:$PATH
D=$(mktemp -d)
trap 'rm -rf "$D"' EXIT
S=$ROOT/target/velc
python3 tests/contracts/table.py --check
python3 verification/proof_map.py --test
python3 verification/contracts.py --archive "$S/libvelc.a"
python3 verification/bounded/trusted/check.py --contracts-only
for mode in correct wrong; do
    args=()
    [[ $mode == correct ]] || args+=(--wrong)
    python3 tests/contracts/run.py --verus "$VERUS_DIR" --lib "$S" --out "$D/$mode" "${args[@]}" scan/scanned_reals
done
