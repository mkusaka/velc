#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
source "$ROOT/verification/stage_sources.sh"
for m in owner node detach;do
 c=wait;file=robust.rs
 if [[ $m == detach ]];then c=thread;file=state.rs;fi
 work=$(stage_verifier_sources "$d/$m" "$c")
 python3 - "$work/$file" "$m" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text();a,b={'owner':('if v&0x40000000!=0{0x7fffffff}','if v&0x40000000!=0{0}'),'node':('Some(n-32)','Some(n-31)'),'detach':('if route==2 && unregister_error!=0{3}', 'if route==2 && unregister_error!=0{2}')}[sys.argv[2]]
assert s.count(a)==1;p.write_text(s.replace(a,b))
PY
 if verus --compile --crate-name "velc_$c" --crate-type lib --edition 2024 --emit=obj -Cpanic=abort "$work/standalone.rs" -o "$d/bad.o" >"$d/$m/log" 2>&1;then exit 1;fi
 grep -q 'postcondition not satisfied' "$d/$m/log" || { cat "$d/$m/log";exit 1;};test ! -e "$d/bad.o"
done
echo 'PASS robust proof controls: ownership, node and detached cleanup mutations rejected before emitting objects'
