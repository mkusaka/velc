#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
s=$(mktemp -d); trap 'rm -rf -- "$s"' EXIT
sed 's/CapabilityQuery::Read => 125/CapabilityQuery::Read => 124/'     "$ROOT/crates/velc-identity/src/standalone.rs" >"$s/standalone.rs"
if verus --crate-name velc_identity --crate-type lib --edition 2024 "$s/standalone.rs" >"$s/log" 2>&1; then
    echo 'Unexpected proof acceptance of incorrect capability selector'; exit 1
fi
grep -F 'postcondition not satisfied' "$s/log" >/dev/null
grep -F 'ensures r == 125' "$s/log" >/dev/null
echo 'PASS capget executable syscall-selector mutation rejected'
