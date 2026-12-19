#!/bin/bash
set -euo pipefail;source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
for k in lookup path;do
 mkdir "$d/$k";cp crates/velc-loader/src/*.rs "$d/$k/"
 python3 - "$d/$k/plugins.rs" "$k" <<'PY'
from pathlib import Path as P
import sys
p=P(sys.argv[1]);s=p.read_text();a,b={'lookup':('out[n]=key;Some((out,n+1))','out[n]=key;Some((out,n))'),'path':('*z=0;','*z=1;')}[sys.argv[2]];assert s.count(a)==1;p.write_text(s.replace(a,b))
PY
 if verus --compile --crate-name velc_loader --crate-type lib --edition 2024 -Cpanic=abort --emit obj -o "$d/$k.o" "$d/$k/standalone.rs" > "$d/$k.log" 2>&1;then exit 1;fi
 test ! -e "$d/$k.o";grep -q 'postcondition not satisfied' "$d/$k.log"
done
echo 'PASS runtime graph proof controls: lost provider and unterminated sibling pathname refused before object emission'
