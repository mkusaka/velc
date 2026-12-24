#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
if [[ -n ${VELC_ENV:-} ]];then source "$VELC_ENV";else source "$root/tools/env.sh";fi
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
cp -a "$root/crates/velc-regex/src" "$d/"
for target in finish window at_boundary slot; do
    cp "$root/crates/velc-regex/src/capture.rs" "$d/src/capture.rs"
    python3 - "$target" "$d/src/capture.rs" <<'PY'
import sys
from pathlib import Path
p=Path(sys.argv[2])
a,b={"finish":("Some(Span{so:start.so,eo:o as isize})","Some(Span{so:start.so,eo:start.so})"),
     "window":("Some(p+k)","Some(p)"),
     "at_boundary":("!(128..=191).contains(&b)","(128..=191).contains(&b)"),
     "slot":("Some(&s)=>s,None=>ABSENT","Some(&s)=>s,None=>Span{so:0,eo:0}")}[sys.argv[1]]
s=p.read_text();assert s.count(a)==1
p.write_text(s.replace(a,b))
PY
    if verus --verify-only-module capture --verify-function "$target" --crate-name velc_regex --crate-type lib --edition 2024 "$d/src/standalone.rs" >"$d/$target.log" 2>&1;then
        echo "incorrect span proof accepted: $target" >&2;exit 1
    fi
    grep -Fq 'postcondition not satisfied' "$d/$target.log" || { cat "$d/$target.log" >&2; exit 1; }
done
echo 'Live regex span close, byte window, UTF-8 boundary and absent-slot mutations rejected'
