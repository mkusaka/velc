#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cp crates/velc-loader/src/* "$d/"
for mode in invalid terminator; do
    cp crates/velc-loader/src/binding.rs "$d/"
    python3 - "$d/binding.rs" "$mode" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]); source=p.read_text()
if sys.argv[2]=='invalid':
    old='''if first_name(table,table.lo as int+offset,end) { assert(table.byte(start.lo)!=0); }
        };
        return Probe::Invalid;'''
    new=old.replace('return Probe::Invalid','return Probe::Miss')
else:
    old='if !terminated { return Probe::Miss; }'
    new='if len==0 && !terminated { return Probe::Miss; }'
assert source.count(old)==1
p.write_text(source.replace(old,new))
PY
    if verus --output-json --crate-type lib --edition 2024 --crate-name velc_loader \
        --verify-only-module binding --verify-function name_probe --compile --emit obj \
        -o "$d/$mode.o" "$d/standalone.rs" > "$d/$mode.json" 2> "$d/$mode.err"; then
        echo "name-probe $mode mutation unexpectedly verified" >&2
        exit 1
    fi
    case "$mode" in
        invalid) expected='postcondition not satisfied' ;;
        terminator) expected='assertion failed' ;;
    esac
    grep -q "$expected" "$d/$mode.err"
    test ! -e "$d/$mode.o"
done
echo 'PASS invalid-name miss and missing terminator mutations rejected by name_probe proof'
