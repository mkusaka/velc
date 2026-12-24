#!/bin/bash
set -euo pipefail;source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
for id in key recursion;do mkdir "$d/$id";cp -a crates/velc-wait/src "$d/$id/src"
 python3 - "$d/$id/src/pi.rs" "$id" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text();a,b={'key':('else if take{134}else{135}','else if take{6}else{135}'),'recursion':('else if kind==2{2}else{3}', 'else if kind==2{3}else{3}')}[sys.argv[2]]
assert s.count(a)==1;p.write_text(s.replace(a,b))
PY
 if verus --compile --crate-name velc_wait --crate-type lib --edition 2024 --emit=obj -Cpanic=abort "$d/$id/src/standalone.rs" -o "$d/bad.o" >"$d/$id/log" 2>&1;then exit 1;fi
 test ! -e "$d/bad.o";grep -q 'postcondition not satisfied' "$d/$id/log" || { cat "$d/$id/log";exit 1;}
done
echo 'PASS PI proof controls: incorrect futex-key and self-deadlock choices both rejected'
