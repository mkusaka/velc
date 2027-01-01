#!/usr/bin/env bash
set -euo pipefail
w=$(mktemp -d)
trap 'rm -rf "$w"' EXIT
bash tests/aarch64/quad/run.sh "$MUSL" "$WORK/run/objs" "$w/quad"
python3 tests/contracts/table.py --check
for mode in correct wrong; do
    args=()
    [[ $mode == correct ]] || args+=(--wrong)
    python3 tests/contracts/run.py --verus "$VERUS" --lib "$SDK/lib" --out "$w/$mode" --jobs 2 "${args[@]}" scan/scanned_reals
done
