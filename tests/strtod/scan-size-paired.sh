#!/usr/bin/env bash
set -euo pipefail
source tools/env.sh
export PATH=$PWD/tools/with-crates:$PATH
D=$(mktemp -d)
trap 'rm -rf "$D"' EXIT
S=$ROOT/target/velc
python3 tests/contracts/table.py --check
bash tests/strtod/cut-check.sh "$S"
bash tests/strtod/hex-range-traps.sh "$S"
bash tests/musl-bugs/check.sh tools/velc-cc "$MUSL_PREFIX"
VELC_FP_IN_ARCHIVE=1 VELC_ROOT="$ROOT" VELC_TEST_OUT="$D/strtod" bash tests/strtod/check-fast.sh
bash tests/strtod/early-hex80.sh "$S"
VELC_ROOT="$ROOT" VELC_TEST_OUT="$D/wcstof" bash tests/wcstof/gate.sh
bash tests/wcstof/negative.sh
VELC_SCAN_IN_ARCHIVE=1 VELC_ROOT="$ROOT" VELC_TEST_OUT="$D/scan" bash tests/scan-float/portable-check.sh
VELC_ROOT="$ROOT" VELC_TEST_OUT="$D/strtold" bash tests/strtold/portable-check.sh
bash tests/strtod/negative.sh
python3 verification/bounded/trusted/check.py --contracts-only
for mode in correct wrong; do
    args=()
    [[ $mode == correct ]] || args+=(--wrong)
    python3 tests/contracts/run.py --verus "$VERUS_DIR" --lib "$S" --out "$D/$mode" "${args[@]}" scan/scanned_reals
done
