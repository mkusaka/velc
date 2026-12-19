#!/bin/bash
set -euo pipefail;source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
for k in zero unordered;do
 mkdir "$d/$k";cp crates/velc-loader/src/*.rs "$d/$k"
 python3 - "$k" "$d/$k" <<'PY'
from pathlib import Path as P
import sys
k,d=sys.argv[1:];file,old,new=('plugins.rs','Some((next,if next==33 {0}else{next+1}))','Some((next,if next==33 {0}else{next}))') if k=='zero' else ('plugins.rs','ids[i]=id;next=after;','ids[i]=if id==0 {0} else {1};next=after;')
p=P(d)/file;s=p.read_text();assert s.count(old)==1;p.write_text(s.replace(old,new))
PY
 if verus --compile --crate-name velc_loader --crate-type lib --edition 2024 -Cpanic=abort --emit obj -o "$d/$k.o" "$d/$k/standalone.rs" >"$d/$k.log" 2>&1;then exit 1;fi
 test ! -e "$d/$k.o";grep -Eq 'postcondition not satisfied|invariant not satisfied' "$d/$k.log"
done
echo 'PASS startup TLS proof controls: reused successor and duplicate actual module IDs rejected before object'
