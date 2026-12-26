#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(realpath "${VELC_ROOT:-$here/../..}")
if [[ -n ${VELC_ENV:-} ]]; then source "$VELC_ENV"; else source "$root/tools/env.sh"; fi
tmp=$(mktemp -d); trap 'rm -rf -- "$tmp"' EXIT
wide=${VELC_WIDE_SOURCE:-$root/crates/velc-wintparse/src}
narrow=${VELC_NARROW_SOURCE:-$root/crates/velc-intparse/src}
for kind in ws offset overflow; do
    home="$tmp/$kind/crates"; mkdir -p "$home"/velc-{wintparse,intparse}/src
    fp="$home/velc-wintparse/src/standalone.rs"
    sp="$home/velc-intparse/src/scanner.rs"
    sed 's|../narrow/scanner.rs|../../velc-intparse/src/scanner.rs|' "$wide/standalone.rs" >"$fp"
    cp "$narrow/scanner.rs" "$sp"
    ln -s "$root/crates/velc-caller" "$home/velc-caller"
    case "$kind" in
        ws) target=$fp; old='||c==0x85||'; new='||c==0x84||';;
        offset) target=$fp; old='if end==0{0}else{start+end}'; new='if end==0{start}else{start+end}';;
        overflow) target=$sp; old='wide > cap as u128'; new='wide >= cap as u128';;
    esac
    python3 - "$target" "$old" "$new" <<'PY'
import sys
from pathlib import Path
p=Path(sys.argv[1]); s=p.read_text(); old,new=sys.argv[2:]
assert s.count(old)==1
p.write_text(s.replace(old,new))
PY
    if verus --compile --crate-name velc_wintparse --crate-type lib --edition 2024 -Cpanic=abort --emit=obj "$fp" -o "$tmp/$kind.o" >"$tmp/$kind.log" 2>&1; then
        echo "accepted incorrect $kind" >&2; exit 1
    fi
    test ! -e "$tmp/$kind.o"
    grep -Eq 'postcondition not satisfied|invariant not satisfied|assertion failed' "$tmp/$kind.log"
    echo "rejected $kind mutation"
done
