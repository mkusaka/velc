#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cp crates/velc-strtod/src/* "$d/"
python3 - "$d/binary80.rs" <<'PY'
import pathlib, sys
p = pathlib.Path(sys.argv[1])
s = p.read_text()
a = "e>=-16000 && e<=16000 && q>=J && tail<=3"
b = "e>=-16000 && e<=16001 && q>=J && tail<=3"
assert s.count(a)==1
p.write_text(s.replace(a,b))
PY
if verus --output-json --crate-type=lib --edition=2024 --verify-only-module float_parse::binary80 \
    --verify-function bounded_reduced_admitted "$d/standalone.rs" >"$d/proof.json" 2>&1; then
    echo 'scope-widening mutation unexpectedly verified' >&2
    exit 1
fi
grep -q 'postcondition not satisfied' "$d/proof.json"
