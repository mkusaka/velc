#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
source "$ROOT/verification/stage_sources.sh"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
s=$(stage_verifier_sources "$d/tree" thread_meta)
sed -i 's/else if value > 0 { EAGAIN } else { 0 }/else if value > 0 { EINVAL } else { 0 }/' "$s/reference_disposition.rs"
! cmp -s crates/velc-thread_meta/src/reference_disposition.rs "$s/reference_disposition.rs"
if verus --compile --crate-type lib --crate-name velc_thread_meta --edition 2024 -Cpanic=abort --emit obj "$s/standalone.rs" -o "$d/mutant.o" > "$d/log" 2>&1; then
    echo 'positive-domain EAGAIN-to-EINVAL mutation unexpectedly verified' >&2; exit 1
fi
test ! -e "$d/mutant.o"
grep -Fq 'postcondition not satisfied' "$d/log"
grep -Fq 'reference_disposition.rs' "$d/log"
echo 'PASS pthread-reference-disposition: incorrect positive EAGAIN selection rejected before object emission'
