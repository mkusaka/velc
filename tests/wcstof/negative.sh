#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
if [[ -n ${VELC_ENV:-} ]];then source "$VELC_ENV";else source "$root/tools/env.sh";fi
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
cp -R "$root/crates/velc-strtod/src/." "$d/"
opts=(--no-cheating --edition 2024 --crate-name velc_strtod --crate-type lib)
cd "$d"
cp wide_source.rs pristine
for which in projection exponent end; do
    cp pristine wide_source.rs
    python3 - "$which" <<'PYMUT'
import sys
from pathlib import Path
p=Path("wide_source.rs")
a,b={
 "projection":("{if c<128 {c as u8}else{b'@'}}","{if c<127 {c as u8}else{b'@'}}"),
 "exponent":("value=if w>0x1_0000_0000i64{0x1_0000_0000i64}else{w};",
             "value=if w>0x1_0000_0000i64{0x0_ffff_ffffi64}else{w};"),
 "end":("used>len-skip {0}else{skip+used}","used>len-skip {0}else{used}"),
}[sys.argv[1]]
s=p.read_text()
assert s.count(a)==1
p.write_text(s.replace(a,b))
PYMUT
    if verus "${opts[@]}" standalone.rs >"$which.log" 2>&1; then echo "mutation accepted: $which" >&2;exit 1;fi
    grep -Eq 'postcondition not satisfied|invariant not satisfied' "$which.log"
done
echo 'actual wide projection, exponent saturation and endptr mutations rejected'
