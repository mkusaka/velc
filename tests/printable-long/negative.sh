#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
python3 - "$d" <<'PY'
from pathlib import Path as P
import sys
s=P('crates/velc-intparse/src/standalone.rs').read_text().split('// POSIX legacy',1)[1]
a=s.index('verus! {');b=s.index('\nconst _: () =',a)
p=P(sys.argv[1]);s='#![no_std]\nuse vstd::prelude::*;\n'+s[a:b];(p/'good.rs').write_text(s)
old='let w=(a as u32)|';assert s.count(old)==1
line=next(x for x in s.splitlines() if old in x);assert '((f as u32)<<30)' in line
(p/'bad.rs').write_text(s.replace(line,line.replace('((f as u32)<<30)','((f as u32)<<29)')))
PY
opts=(--no-cheating --compile --crate-name printable_long_checks --crate-type lib --edition 2024 -C panic=abort -A dead_code --emit obj)
verus "${opts[@]}" -o "$d/good.o" "$d/good.rs">"$d/good.log" 2>&1;[[ -s "$d/good.o" ]]
if verus "${opts[@]}" -o "$d/bad.o" "$d/bad.rs">"$d/bad.log" 2>&1;then exit 1;fi
test ! -e "$d/bad.o"
grep -Eq '^error: (requires not satisfied|postcondition not satisfied|assertion failed|`bit_vector` assertion)' "$d/bad.log"
echo 'PASS printable long: strict numeral kernel and real misaligned sixth digit rejection'
