#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cp crates/velc-strtod/src/* "$d/"
python3 - "$d/binary80.rs" <<'PY'
import pathlib,sys
p=pathlib.Path(sys.argv[1]);s=p.read_text()
a="if dpos>8222 && digits>0 && digits<=320"
assert s.count(a)==1
p.write_text(s.replace(a,"if dpos>=8222 && digits>0 && digits<=320"))
PY
if verus --output-json --crate-type=lib --edition=2024 --verify-only-module float_parse::binary80 \
    --verify-function early_dec80_overflow "$d/standalone.rs" >"$d/proof.json" 2>&1; then
    echo 'early-overflow threshold mutation unexpectedly verified' >&2
    exit 1
fi
grep -q 'postcondition not satisfied' "$d/proof.json"
