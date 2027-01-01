#!/usr/bin/env bash
set -euo pipefail
source tools/env.sh
export PATH=$PWD/tools/with-crates:$PATH
S=$ROOT/target/velc
for check in full-divisor x87-plan-negative s64-divisor-negative near-min-dec80 \
    deeper-min-dec80 s64-divisor s65-floor normal-dec80-overflow early-dec80-overflow \
    early-dec80-underflow bounded-pc reduced-pc-heldout; do
    bash "tests/strtod/$check.sh" "$S"
done
VELC_X87_REQUIRE_ALL_PC=1 bash tests/strtod/x87-plan-check.sh "$S"
VELC_TEST_OUT="$ROOT/target/review123b-scan80" bash tests/scan80/portable.sh
for group in scan stdio; do bash tests/static.sh "$S" pool "$group"; done
bash tests/static.sh "$ROOT/target/sse2" pool scan
python3 verification/mutants.py --jobs 4 scan:alloc_extent scan:store scan:admits scan:scale scan:spell stdio:text_extent stdio:parse stdio:set_contains
