#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
cp crates/velc-stdio/src/* "$t/"
sed -i 's/{Some(1023)}/{Some(1024)}/' "$t/syslog.rs"
if cmp -s crates/velc-stdio/src/syslog.rs "$t/syslog.rs"; then exit 1; fi
if verus --output-json --compile --crate-name velc_stdio --crate-type lib --edition 2024 \
    -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings \
    "$t/standalone.rs" -o "$t/mutant.o" >"$t/result.json" 2>"$t/errors"; then
    echo 'wrong syslog output bound verified' >&2; exit 1
fi
test ! -e "$t/mutant.o"
grep -F 'postcondition not satisfied' "$t/errors" >/dev/null
grep -F 'syslog.rs:' "$t/errors" >/dev/null
echo 'PASS out-of-frame syslog cursor rejected before object emission'
