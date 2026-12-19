#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
if [[ -n ${VELC_ENV:-} ]];then source "$VELC_ENV";else source "$root/tools/env.sh";fi
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
cp -a "$root/crates" "$d/"
cd "$d"
for t in transform fold alloc; do
    case "$t" in
    transform) s=crates/velc-string/src/wide.rs; a=(--crate-name velc --edition 2021 crates/velc-ffi/src/lib.rs);;
    fold) s=crates/velc-wctype/src/case_strings.rs; a=(--crate-name velc_wctype --edition 2024 crates/velc-wctype/src/standalone.rs);;
    alloc) s=crates/velc-dup/src/standalone.rs; a=(--crate-name velc_dup --edition 2024 crates/velc-dup/src/standalone.rs);;
    esac
    cp "$s" pristine
    python3 - "$t" "$s" <<'PYMUT'
import sys
from pathlib import Path
a,b={
    "transform":("if cap==0 {None} else if len<cap {Some(len)} else {Some(cap-1)}",
                 "if cap==0 {None} else if len<cap {Some(len)} else {Some(cap)}"),
    "fold":("    l.wrapping_sub(r) as i32\n","    r.wrapping_sub(l) as i32\n"),
    "alloc":("else {Some((len+1,(len+1)*4))}","else {Some((len+1,len*4))}"),
}[sys.argv[1]]
p=Path(sys.argv[2]);s=p.read_text();assert s.count(a)==1;p.write_text(s.replace(a,b))
PYMUT
    if verus --crate-type lib "${a[@]}" >"$t.log" 2>&1; then echo "mutation accepted: $t" >&2;exit 1;fi
    grep -Fq 'postcondition not satisfied' "$t.log"
    cp pristine "$s"
done
echo 'Actual transform truncation, folded difference, and owned allocation proof mutations rejected'
