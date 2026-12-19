#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -a crates/velc-wait/src "$d/src"
for mutant in operation final;do
 cp crates/velc-wait/src/standalone.rs "$d/src/standalone.rs"
 python3 - "$d/src/standalone.rs" "$mutant" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);a={'operation':('{if shared{op-128}else{op}}','{if shared{op}else{op}}'),'final':(';old==0x80000001}', ';old==0x80000002}')}[sys.argv[2]]
s=p.read_text();assert s.count(a[0])==1;p.write_text(s.replace(*a))
PY
 test ! -e "$d/mutant.o"
 if verus --compile --crate-name velc_wait --crate-type lib --edition 2024 --emit=obj -Cpanic=abort "$d/src/standalone.rs" -o "$d/mutant.o" >"$d/$mutant.log" 2>&1;then echo "incorrect $mutant was accepted" >&2;exit 1;fi
 grep -q 'postcondition not satisfied' "$d/$mutant.log" || { cat "$d/$mutant.log";exit 1; }
 test ! -e "$d/mutant.o"
done
echo 'Shared futex-key misrouting and wrong final-waiter wake decisions both rejected before object emission'
