#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(realpath "${VELC_ROOT:-$here/../..}")
if [[ -n ${VELC_ENV:-} ]]; then source "$VELC_ENV"; else source "$root/tools/env.sh"; fi
temp=$(mktemp -d)
trap 'rm -rf -- "$temp"' EXIT
cp "$root/crates/velc-scan/src/"* "$temp/"
python3 - "$temp/lib.rs" <<'PY'
import sys
from pathlib import Path
p=Path(sys.argv[1]);s=p.read_text()
old="if fp{narrow||extended}else{!extended}"
assert s.count(old)==2
a=s.rindex(old)
p.write_text(s[:a]+s[a:].replace(old,"if fp{narrow||extended}else{true}",1))
PY
if verus --no-cheating --compile --crate-name velc_scan --crate-type lib --edition 2024 -Cpanic=abort --emit=obj "$temp/standalone.rs" -o "$temp/changed.o" >"$temp/log" 2>&1; then
   echo "invalid extended integer modifier escaped" >&2; exit 1
fi
test ! -e "$temp/changed.o"
grep -Fq 'postcondition not satisfied' "$temp/log"
echo 'rejected extended modifier accepted on a nonfloating field mutation'
