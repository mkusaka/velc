#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
if [[ -n ${VELC_ENV:-} ]];then source "$VELC_ENV";else source "$root/tools/env.sh";fi
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
for name in masks cases bias; do
    cp "$root/crates/velc-ctype/src/table.rs" "$d/table.rs"
    python3 - "$name" "$d/table.rs" <<'PY'
import sys
from pathlib import Path
p=Path(sys.argv[2])
a,b={"masks":("table[i]=mask(i as i32-128)","table[i]=mask(i as i32-127)"),
     "cases":("table[i]=case_slot(i as i32-128,upper)","table[i]=case_slot(i as i32-128,!upper)"),
     "bias":("{128}","{127}")}[sys.argv[1]]
s=p.read_text();assert s.count(a)==1
p.write_text(s.replace(a,b))
PY
    if verus --verify-root --verify-function "$name" --crate-name ctype_table --crate-type lib --edition 2021 "$d/table.rs" >"$d/$name.log" 2>&1;then
        echo "incorrect ctype table proof accepted: $name" >&2;exit 1
    fi
    grep -Eq 'postcondition not satisfied|invariant not satisfied' "$d/$name.log" || { cat "$d/$name.log" >&2; exit 1; }
done
echo 'Actual mask-table index, case-table mapping and pointer bias mutations rejected'
