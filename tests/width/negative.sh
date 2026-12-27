#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
if [[ -n ${VELC_ENV:-} ]];then source "$VELC_ENV";else source "$root/tools/env.sh";fi
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
cp -a "$root/crates" "$d/"
cd "$d"
src=crates/velc-string/src/width.rs
cp "$src" pristine
for t in total stop classify; do
    cp pristine "$src"
    python3 - "$t" "$src" <<'PYMUT'
import sys
from pathlib import Path
p=Path(sys.argv[2])
old,new={
    "total":("total+=k as u64;","total+=0;"),
    "stop":("return 0;\n    }\n    unsafe{span(","return 1;\n    }\n    unsafe{span("),
    "classify":("else if 0x20000<=x&&x<0x40000{2}","else if 0x20000<=x&&x<0x40000{1}"),
}[sys.argv[1]]
s=p.read_text();assert s.count(old)==1;p.write_text(s.replace(old,new))
PYMUT
    target=span
    if [[ $t == stop ]];then target=columns;fi
    if [[ $t == classify ]];then target=classify;fi
    if verus --rlimit 15 --verify-function "$target" --verify-only-module strings::wide::column_width --crate-name velc --crate-type lib --edition 2021 crates/velc-ffi/src/lib.rs >"$t.log" 2>&1;then
        echo "mutation accepted: $t" >&2
        exit 1
    fi
    grep -Eq 'postcondition not satisfied|assertion failed|invariant not satisfied' "$t.log" || { cat "$t.log" >&2; exit 1; }
done
echo 'Actual accumulator, zero-length limit, and high-width classification mutations rejected'
