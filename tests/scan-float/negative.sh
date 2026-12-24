#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
r=$(realpath "${VELC_ROOT:-$here/../..}")
if [[ -n ${VELC_ENV:-} ]]; then source "$VELC_ENV"; else source "$r/tools/env.sh"; fi
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
for kind in scan strtod; do
    case "$kind" in
        scan) src=${VELC_SCAN_SOURCE:-"$r/crates/velc-scan/src"}; before='Some(i+used)'; after='Some(i)';;
        strtod) src=${VELC_FP_SOURCE:-"$r/crates/velc-strtod/src"}; before='strict&&marker==next}'; after='false}';;
    esac
    mkdir "$out/$kind"
    cp "$src/"* "$out/$kind/"
    python3 - "$out/$kind/lib.rs" "$before" "$after" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1])
s=p.read_text()
old,new=sys.argv[2:]
assert s.count(old)==1
p.write_text(s.replace(old,new))
PY
    if verus --no-cheating --compile --crate-name "velc_$kind" --edition 2024 --crate-type lib -Cpanic=abort --emit=obj "$out/$kind/standalone.rs" -o "$out/$kind.o" >"$out/$kind.log" 2>&1; then
        echo "mutation escaped: $kind" >&2; exit 1
    fi
    test ! -e "$out/$kind.o"
    grep -Fq 'postcondition not satisfied' "$out/$kind.log"
    printf 'rejected scanner %s contract mutation\n' "$kind"
done
