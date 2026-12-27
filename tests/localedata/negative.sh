#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
if [[ -n ${VELC_ENV:-} ]];then source "$VELC_ENV";else source "$root/tools/env.sh";fi
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
cp -a "$root"/crates/velc-{arch,caller,contract,ffi,lock,mb} "$d/"
cd "$d/velc-mb"
p=src/locale_ext.rs
for t in time message; do
    cp "$root/crates/velc-mb/src/locale_ext.rs" "$p"
    python3 - "$t" "$p" <<'PY'
import sys
from pathlib import Path
p=Path(sys.argv[2])
old,new={"time":("4=>InfoSlot{table:2,at:index as usize}","4=>InfoSlot{table:2,at:index as usize+1}"),
         "message":("5=>InfoSlot{table:3,at:index as usize}","5=>InfoSlot{table:2,at:index as usize}")}[sys.argv[1]]
s=p.read_text()
assert s.count(old)==1
p.write_text(s.replace(old,new))
PY
    if verus --verify-only-module multibyte::locale_ext --verify-function info_slot --crate-name velc_mb --crate-type lib --edition 2024 src/standalone.rs >"$t.log" 2>&1;then
        echo "wrong locale slot accepted: $t" >&2
        exit 1
    fi
    grep -Fq 'postcondition not satisfied' "$t.log" || { cat "$t.log" >&2; exit 1; }
done
echo 'Live locale time-slot and message-table route mutations rejected'
