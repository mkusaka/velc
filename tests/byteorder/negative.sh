#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
t=$(mktemp -d);trap 'rm -rf -- "$t"' EXIT
cp -R crates/velc-net/src "$t/net"
sed -i "s|\.\./\.\./velc-caller|$ROOT/crates/velc-caller|" "$t/net/standalone.rs"
python3 - "$t/net/checks.rs" <<'PY'
import sys
from pathlib import Path
p=Path(sys.argv[1]);s=p.read_text()
a='let r=(x%256)*16777216 + ((x/256)%256)*65536'
assert s.count(a)==1
p.write_text(s.replace(a,a.replace('*65536','*256')))
PY
if verus --compile --crate-name velc_net --crate-type lib --edition 2024 --emit=obj -C panic=abort "$t/net/standalone.rs" -o "$t/wrong.o" >"$t/log" 2>&1;then
 echo 'incorrect byte slot accepted' >&2;exit 1
fi
grep -Eq 'error: (assertion failed|postcondition not satisfied|precondition not satisfied|requires not satisfied)' "$t/log"
test ! -e "$t/wrong.o"
echo 'PASS actual misplaced byte rejected before object emission'
