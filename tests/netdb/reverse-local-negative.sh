#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf "$d"' EXIT
cp crates/velc-netdb/src/* "$d/"
for kind in space spans;do
 cp crates/velc-netdb/src/local.rs "$d/"
 python3 - "$d/local.rs" "$kind" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text()
a,b= ('9 | 10 | 11 | 12 | 13 | 32','9 | 10 | 12 | 13 | 32') if sys.argv[2]=='space' else ('name_end-name_start>255','name_end-name_start>256')
assert s.count(a)==1
p.write_text(s.replace(a,b))
PY
 if verus --verify-only-module local --verify-function reverse_"$kind" --crate-name velc_netdb --crate-type lib --edition 2024 --compile --emit=obj -o "$d/$kind.o" "$d/standalone.rs" >"$d/$kind.log" 2>&1; then exit 1; fi
 grep -q 'postcondition not satisfied' "$d/$kind.log" || { cat "$d/$kind.log" >&2; exit 1; }
 test ! -e "$d/$kind.o"
done
