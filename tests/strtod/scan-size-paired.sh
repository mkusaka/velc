#!/usr/bin/env bash
set -euo pipefail
source tools/env.sh
export PATH=$PWD/tools/with-crates:$PATH
S=$ROOT/target/velc
for check in full-divisor x87-plan-negative s64-divisor-negative near-min-dec80; do
    bash "tests/strtod/$check.sh" "$S"
done
