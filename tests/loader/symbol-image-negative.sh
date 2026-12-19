#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
source verification/stage_sources.sh
tmp=$(mktemp -d);trap 'rm -rf -- "$tmp"' EXIT
for case in field slot;do
    p=$(stage_verifier_sources "$tmp/$case" loader)
    python3 - "$p" "$case" <<'PY'
from pathlib import Path
import sys
root=Path(sys.argv[1]);case=sys.argv[2]
if case=='field':
    f=root/'layout.rs'
    a='ndx:symbol_word16(block,p+6),'
    b='ndx:symbol_word16(block,p+4),'
else:
    f=root/'binding.rs'
    a='symbol(m.symbols,m.symbols.lo+index*24)'
    b='symbol(m.symbols,m.symbols.lo+24)'
s=f.read_text()
assert s.count(a)==1
f.write_text(s.replace(a,b,1))
PY
    opts=(--crate-name velc_loader --crate-type lib --edition 2024 -Cpanic=abort --verify-only-module binding --verify-function fetch)
    if [[ $case == field ]];then
       opts=(--crate-name velc_loader --crate-type lib --edition 2024 -Cpanic=abort --verify-only-module layout --verify-function symbol)
    fi
    if verus "${opts[@]}" --compile --emit obj -o "$tmp/$case.o" "$p/standalone.rs" > "$tmp/$case.log" 2>&1;then
        echo "unexpected acceptance of ELF symbol $case mutant" >&2
        exit 1
    fi
    grep -Fq 'postcondition not satisfied' "$tmp/$case.log"
    grep -Fq elf_symbol "$tmp/$case.log"
    test ! -e "$tmp/$case.o"
done
echo 'PASS real ELF64 symbol wrong field and in-bounds wrong slot rejected before object'
