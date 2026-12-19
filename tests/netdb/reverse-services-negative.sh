#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf "$d"' EXIT
cp crates/velc-netdb/src/* "$d/"
for kind in service_spans port digit;do
 fn=$kind; [[ $kind != digit ]] || fn=port
 cp crates/velc-netdb/src/local.rs "$d/"
 python3 - "$d/local.rs" "$kind" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text()
changes={"service_spans":("b-a>31","b-a>32"),
 "port":("decimal(n,(d-48) as u32,65535)","decimal(n,(d-48) as u32,65536)"),
 "digit":("decimal(n,(d-48) as u32,65535)","decimal(n,(57-d) as u32,65535)")}
a,b=changes[sys.argv[2]]
assert s.count(a)==1
p.write_text(s.replace(a,b))
PY
 if verus --verify-only-module local --verify-function reverse_"$fn" --crate-name velc_netdb --crate-type lib --edition 2024 --compile --emit=obj -o "$d/$kind.o" "$d/standalone.rs" >"$d/$kind.log" 2>&1; then exit 1; fi
 grep -Eq 'postcondition not satisfied|invariant not satisfied' "$d/$kind.log" || { cat "$d/$kind.log" >&2; exit 1; }
 test ! -e "$d/$kind.o"
 echo "PASS real reverse service $kind proof mutation rejected before object"
done
