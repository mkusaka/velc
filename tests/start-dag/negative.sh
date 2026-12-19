#!/bin/bash
set -euo pipefail;source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
for k in bfs children;do
 mkdir "$d/$k";cp crates/velc-loader/src/*.rs "$d/$k/"
 python3 - "$d/$k/plugins.rs" "$k" <<'END'
from pathlib import Path as P
import sys
p=P(sys.argv[1]);a,b=('Some((b,n+1))','Some((b,n))') if sys.argv[2]=='bfs' else ('if v!=usize::MAX && !seen_before(order,pos,v)','if v!=usize::MAX && false && !seen_before(order,pos,v)')
s=p.read_text();assert s.count(a)==1;p.write_text(s.replace(a,b))
END
 if verus --compile --crate-name velc_loader --crate-type lib --edition 2024 -Cpanic=abort --emit obj -o "$d/$k.o" "$d/$k/standalone.rs" >"$d/$k.log" 2>&1;then exit 1;fi
 test ! -e "$d/$k.o";grep -Eq 'postcondition not satisfied|invariant not satisfied' "$d/$k.log"
done
echo 'PASS startup DAG proof controls: dropped BFS insertion and unchecked child order rejected before any object'
