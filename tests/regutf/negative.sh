#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
if [[ -n ${VELC_ENV:-} ]];then source "$VELC_ENV";else source "$root/tools/env.sh";fi
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
cp -a "$root/crates/velc-regex/src" "$d/"
for name in char_advance regex_range; do
    cp "$root/crates/velc-regex/src/standalone.rs" "$d/src/standalone.rs"
    python3 - "$name" "$d/src/standalone.rs" <<'PY'
import sys
from pathlib import Path
p=Path(sys.argv[2])
a,b={"char_advance":("Some(p+w as usize)","Some(p+1)"),
     "regex_range":("{a<=x&&x<=b}","{a<x&&x<=b}")}[sys.argv[1]]
s=p.read_text();assert s.count(a)==1
p.write_text(s.replace(a,b))
PY
    if verus --verify-root --verify-function "$name" --crate-name velc_regex --crate-type lib --edition 2024 "$d/src/standalone.rs" >"$d/$name.log" 2>&1;then
        echo "regex mutation accepted: $name" >&2;exit 1
    fi
    grep -Fq 'postcondition not satisfied' "$d/$name.log" || { cat "$d/$name.log" >&2; exit 1; }
done
echo 'Actual UTF-8 stride and range endpoint mutations rejected'
