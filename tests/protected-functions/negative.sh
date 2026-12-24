#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
for k in visibility ownership extent;do
 mkdir "$d/$k";cp crates/velc-loader/src/*.rs "$d/$k/"
 python3 - "$d/$k/binding.rs" "$k" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text();o,n={'extent':('s.info&15==2 && !m.image.text.has(w.lo,n)','s.info&15==2 && !m.image.owns(w.lo,n)'), 'visibility':('other==3 && ndx!=0','other==0 && ndx!=0'),'ownership':('(elf_local && protected_code(s.info,s.other,s.ndx))','(false && protected_code(s.info,s.other,s.ndx))')}[sys.argv[2]]; assert s.count(o)==1;p.write_text(s.replace(o,n))
PY
 if verus --compile --crate-name velc_loader --crate-type lib --edition 2024 -Cpanic=abort --emit obj -o "$d/$k.o" "$d/$k/standalone.rs" > "$d/$k.log" 2>&1;then exit 1;fi
 test ! -e "$d/$k.o";grep -q 'postcondition not satisfied' "$d/$k.log"
done
echo 'PASS protected binding proof controls: wrong visibility, executable extent or owner refused before object emission'
