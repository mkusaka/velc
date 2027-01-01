#!/usr/bin/env bash
set -euo pipefail
source tools/env.sh
export PATH=$PWD/tools/with-crates:$PATH
D=$(mktemp -d)
trap 'rm -rf "$D"' EXIT
bash tests/strtod/full-divisor.sh target/velc
bash tests/strtod/s64-divisor.sh target/velc
bash tests/strtod/s64-divisor-negative.sh
VELC_TEST_OUT="$D/scan80" bash tests/scan80/portable.sh
python3 tests/contracts/table.py --check
python3 verification/bounded/trusted/check.py --contracts-only
