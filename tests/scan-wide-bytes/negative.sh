#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
if [[ -n ${VELC_ENV:-} ]];then source "$VELC_ENV";else source "$root/tools/env.sh";fi
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
cp -R "$root/crates/velc-scan/src/." "$d/"
opts=(--edition 2024 --crate-name velc_scan --crate-type lib)
v=wide_bytes.rs
cd "$d"
cp "$v" pristine
for rule in cursor reject terminator; do
    cp pristine "$v"
    python3 - "$rule" "$v" <<'PYMUTATION'
from pathlib import Path
import sys
mod=Path(sys.argv[2])
needle, replacement={
 "cursor":("written:old.written + if complete {1}else{0}","written:old.written + if complete {0}else{0}"),
 "reject":("{!initial}","{initial}"),
 "terminator":("if matches!(outcome,Outcome::Complete) && t!=b'c'","if matches!(outcome,Outcome::Complete) && t==b'c'"),
}[sys.argv[1]]
source=mod.read_text()
assert source.count(needle)==1
mod.write_text(source.replace(needle,replacement))
PYMUTATION
    ! cmp -s pristine "$v" || exit 99
    if verus "${opts[@]}" standalone.rs >"$rule.log" 2>&1; then echo "mutation accepted: $rule" >&2; exit 1; fi
    grep -Fq 'postcondition not satisfied' "$rule.log"
done
echo 'actual byte/wchar count, partial-character delimiter and terminator mutations rejected'
