#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
if [[ -n ${VELC_ENV:-} ]];then source "$VELC_ENV";else source "$root/tools/env.sh";fi
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
for target in value fuzzy close_kind packed; do
    if [[ $target == value ]];then
        cp "$root/crates/velc-wctype/src/descriptor.rs" "$d/impl.rs"
    else
        cp "$root/crates/velc-iconv/src/name_proof.rs" "$d/impl.rs"
    fi
    python3 - "$target" "$d/impl.rs" <<'PY'
import sys
from pathlib import Path
p=Path(sys.argv[2])
a,b={"value":("\n        row.1\n","\n        0\n"),
     "fuzzy":("if (a|32)!=b","if a!=b"),
     "close_kind":("if tail==0{1}else{2}","if tail==0{2}else{1}"),
     "packed":("let code=1+256","let code=2+256")}[sys.argv[1]]
s=p.read_text();assert s.count(a)==1
p.write_text(s.replace(a,b))
PY
    if verus --verify-root --verify-function "$target" --crate-name dictionary --crate-type lib --edition 2024 "$d/impl.rs" >"$d/$target.log" 2>&1;then
        echo "incorrect dictionary proof accepted: $target" >&2;exit 1
    fi
    grep -Eq 'postcondition not satisfied|invariant not satisfied|requires not satisfied' "$d/$target.log" || { cat "$d/$target.log" >&2; exit 1; }
done
echo 'Live descriptor value, alias fold, lifetime routing and tag parity mutations rejected'
