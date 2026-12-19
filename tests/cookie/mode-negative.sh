#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
s=$(mktemp -d); trap 'rm -rf -- "$s"' EXIT
cp -r "$ROOT/crates/velc-stdio/src" "$s/"
python3 - "$s/src/output_bounds.rs" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text()
a='    Some(plan.access)'
assert s.count(a)==1
p.write_text(s.replace(a,'    Some(plan.access & WR)'))
PY
if verus --crate-name velc_stdio --crate-type lib --edition 2024 "$s/src/standalone.rs" >"$s/log" 2>&1; then
    echo 'Unexpected proof acceptance of dropping read access'; exit 1
fi
grep -F 'postcondition not satisfied' "$s/log" >/dev/null
grep -F 'cookie_mode_scan' "$s/log" >/dev/null || grep -F 'Some(plan.access & WR)' "$s/log" >/dev/null
echo 'PASS fopencookie executable access-projection mutation rejected'
