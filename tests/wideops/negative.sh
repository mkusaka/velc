#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
if [[ -n ${VELC_ENV:-} ]];then source "$VELC_ENV";else source "$root/tools/env.sh";fi
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
cp -a "$root/crates" "$d/"
cd "$d"
src=crates/velc-string/src/wide_ops.rs
cp "$src" pristine
for t in terminator membership continuation; do
    cp pristine "$src"
    python3 - "$t" "$src" <<'PYMUT'
import sys
from pathlib import Path
p=Path(sys.argv[2])
old,new={
    "terminator":("put(&mut dst,at+n,0)","put(&mut dst,at+n,1)"),
    "membership":("if unsafe {read(set,i,Ghost(a))}==c {\n            proof {let _=i as int;}\n            return true;",
                  "if unsafe {read(set,i,Ghost(a))}==c {\n            proof {let _=i as int;}\n            return false;"),
    "continuation":("pointer(p,search.end+1,Ghost(a))","pointer(p,search.end,Ghost(a))"),
}[sys.argv[1]]
s=p.read_text();assert s.count(old)==1;p.write_text(s.replace(old,new))
PYMUT
    if verus --crate-name velc --crate-type lib --edition 2021 crates/velc-ffi/src/lib.rs >"$t.log" 2>&1;then
        echo "mutation accepted: $t" >&2
        exit 1
    fi
    grep -Eq 'postcondition not satisfied|assertion failed' "$t.log"
done
echo 'Real append NUL, set membership, and continuation pointer mutations rejected'
