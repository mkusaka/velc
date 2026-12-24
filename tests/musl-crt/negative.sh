#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
mkdir -p "$t/crates"/{velc-rt,velc-thread}/src
cp crates/velc-rt/src/* "$t/crates/velc-rt/src/"
cp crates/velc-thread/src/cancel_state.rs "$t/crates/velc-thread/src/"
sed -i 's/let n=argc as usize+1;/let n=argc as usize;/' "$t/crates/velc-rt/src/startup_checks.rs"
if verus --output-json --compile --crate-name velc_runtime --crate-type lib --edition 2024 \
   -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings \
   "$t/crates/velc-rt/src/standalone.rs" -o "$t/mutant.o" >"$t/result.json" 2>"$t/errors"; then
    echo 'incorrect envp stride verified' >&2; exit 1
fi
test ! -e "$t/mutant.o"
grep -F 'postcondition not satisfied' "$t/errors" >/dev/null
grep -F 'startup_checks.rs:' "$t/errors" >/dev/null
echo 'PASS incorrect conventional CRT envp stride rejected before object emission'
