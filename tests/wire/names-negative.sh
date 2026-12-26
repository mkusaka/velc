#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
if [[ -n ${VELC_ENV:-} ]];then source "$VELC_ENV";else source "$root/tools/env.sh";fi
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
cp -a "$root/crates/velc-net/src" "$d/"
sed -i "s|\.\./\.\./velc-caller|$root/crates/velc-caller|" "$d/src/standalone.rs"
cd "$d"
p=src/wire_names.rs
cp "$p" pristine
for t in target octets label; do
    cp pristine "$p"
    python3 - "$t" "$p" <<'PY'
import sys
from pathlib import Path
p=Path(sys.argv[2])
old,new={
    "target":("256*low+b as usize","128*low+b as usize"),
    "octets":("{ k<=n-p }","{ k<n-p }"),
    "label":("\n    o+k\n","\n    o\n"),
}[sys.argv[1]]
s=p.read_text()
assert s.count(old)==1
p.write_text(s.replace(old,new))
PY
    if verus --verify-only-module wire_names --verify-function "$t" --crate-name velc_net --crate-type lib --edition 2024 src/standalone.rs >"$t.log" 2>&1;then
        echo "mutation accepted: $t" >&2
        exit 1
    fi
    grep -Eq 'postcondition not satisfied|assertion failed|invariant not satisfied' "$t.log" || { cat "$t.log" >&2; exit 1; }
done
echo 'Reference offset, available octet and label output cursor mutations rejected'
