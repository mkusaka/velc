#!/bin/bash
set -euo pipefail;source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
source "$ROOT/verification/stage_sources.sh"
for group in argv spill retry;do
 case "$group" in argv|spill)m=execpath;f=variadic;;*)m=fsmeta;f=checks;;esac
 work=$(stage_verifier_sources "$d/$group" "$m")
 python3 - "$work/$f.rs" "$group" <<'PY'
from pathlib import Path as P
import sys
p=P(sys.argv[1]);s=p.read_text();a,b={'argv':('*slot = *value;j+=1','*slot=null;j+=1'),'spill':('(false,n-4)','(false,n-3)'),'retry':('raw==usize::MAX-37','raw==usize::MAX-36')}[sys.argv[2]];assert s.count(a)==1;p.write_text(s.replace(a,b))
PY
 if verus --compile --crate-name "velc_$m" --crate-type lib --edition 2024 -Cpanic=abort --emit obj -o "$d/$group.o" "$work/standalone.rs" >"$d/$group.log" 2>&1;then exit 1;fi
 test ! -e "$d/$group.o";grep -Eq 'postcondition not satisfied|invariant not satisfied' "$d/$group.log"
done
echo 'PASS exec-list proof mutations: lost stack argument, wrong vararg lane and incorrect ENOSYS fallback all refused without object'
