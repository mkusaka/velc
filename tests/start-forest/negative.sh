#!/bin/bash
set -euo pipefail;source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
for k in bounded duplicate;do
 mkdir "$d/$k";cp crates/velc-loader/src/*.rs "$d/$k/"
 python3 - "$k" "$d/$k" <<'PY'
from pathlib import Path as P
import sys
k,d=sys.argv[1:];file,a,b=('tables.rs','if t.count>=9 {return None;}','if t.count>9 {return None;}') if k=='bounded' else ('plugins.rs','item>=count || seen_before(order,i,item) ||','item>=count || false ||')
p=P(d)/file;s=p.read_text();assert s.count(a)==1;p.write_text(s.replace(a,b))
PY
 if verus --compile --crate-name velc_loader --crate-type lib --edition 2024 -Cpanic=abort --emit obj -o "$d/$k.o" "$d/$k/standalone.rs" >"$d/$k.log" 2>&1;then exit 1;fi
 test ! -e "$d/$k.o";grep -Eq 'precondition not met: index in bounds|out of bounds|invariant not satisfied|possible arithmetic underflow/overflow|postcondition not satisfied|precondition not satisfied' "$d/$k.log"
done
echo 'PASS startup forest proof controls: out-of-range input cursor and duplicate initialization schedule rejected before object'
