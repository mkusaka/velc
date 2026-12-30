#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(realpath "${VELC_ROOT:-$here/../..}")
if [[ -n ${VELC_ENV:-} ]]; then source "$VELC_ENV"; else source "$root/tools/env.sh"; fi
src=${VELC_FP_SOURCE:-$root/crates/velc-strtod/src}
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
for t in carry hexadecimal; do
    mkdir "$out/$t"
    cp "$src/"{standalone.rs,lib.rs,binary80.rs,binary80.S,decimal_workspace.rs,wide_source.rs,limbs.rs,scaled.rs} "$out/$t/"
    case "$t" in
    carry) old='else if q==u64::MAX {(J,true)}'; new='else if q==u64::MAX {(0,true)}';;
    hexadecimal) old='(2*first+1,0,bias,up)'; new='(2*first,0,bias,up)';;
    esac
    python3 - "$out/$t/binary80.rs" "$old" "$new" <<'PY'
from pathlib import Path
import sys
path,old,new=sys.argv[1:]
p=Path(path); s=p.read_text(); assert s.count(old)==1
p.write_text(s.replace(old,new))
PY
    if verus --no-cheating --compile --crate-name velc_strtod --crate-type lib --edition 2024 -Cpanic=abort --emit=obj "$out/$t/standalone.rs" -o "$out/$t.o" >"$out/$t.log" 2>&1; then
        echo "wrong binary80 $t implementation was admitted" >&2; exit 1
    fi
    test ! -e "$out/$t.o"
    grep -Fq 'postcondition not satisfied' "$out/$t.log"
    printf 'rejected binary80 %s mutation\n' "$t"
done
