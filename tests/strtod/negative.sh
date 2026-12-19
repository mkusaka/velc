#!/usr/bin/env bash
# Real verifier negative: replace the actual staged directed rounding
# branch with false while preserving its spec. No output should be emitted.
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
src=${VELC_FP_SOURCE:-$here/../../crates/velc-strtod/src}
if [[ -n ${VELC_ENV:-} ]]; then source "$VELC_ENV"
else source "$here/../../tools/env.sh"; fi
tmp=$(mktemp -d);trap 'rm -rf "$tmp"' EXIT
cp "$src/"*.rs "$src/"*.S "$tmp/"
python3 - "$tmp/lib.rs" <<'PY'
from pathlib import Path
import re,sys
p=Path(sys.argv[1]);s=p.read_text()
i=s.index("fn split_round(");e=s.index("fn half_carry_policy(",i)
t=s[i:e]
# Executable expression starts after the closing ensures parenthesis.
a=t.index("{",t.index("ensures"));b=t.index("}",a)
t=t[:a]+"{false}"+t[b+1:]
p.write_text(s[:i]+t+s[e:])
PY
if verus --compile --edition 2024 --crate-type lib \
    -Copt-level=3 -Cpanic=abort --emit=obj "$tmp/standalone.rs" -o "$tmp/mutant.o" >"$tmp/log" 2>&1; then
    echo "floating staged-rounding mutation incorrectly verified" >&2; exit 1
fi
test ! -e "$tmp/mutant.o"
grep -q 'postcondition not satisfied' "$tmp/log" || { cat "$tmp/log"; exit 1; }
echo 'PASS actual floating staged-rounding mutation rejected; no emitted object'
