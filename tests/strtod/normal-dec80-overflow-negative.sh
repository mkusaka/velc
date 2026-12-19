#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cp crates/velc-strtod/src/* "$d/"
python3 - "$d/binary80.rs" <<'PY'
import pathlib,sys
p=pathlib.Path(sys.argv[1]);s=p.read_text()
a="&& e>=16385 && e<=16390"
assert s.count(a)==1
p.write_text(s.replace(a,"&& e>=16384 && e<=16390"))
PY
if verus --output-json --crate-type=lib --edition=2024 --verify-only-module float_parse::binary80 \
    --verify-function normal_overflow_stage "$d/standalone.rs" >"$d/proof.json" 2>&1; then
    echo 'workspace-overflow threshold mutation unexpectedly verified' >&2
    exit 1
fi
grep -q 'postcondition not satisfied' "$d/proof.json"
cp crates/velc-strtod/src/binary80.rs "$d/"
python3 - "$d/binary80.rs" <<'PY'
import pathlib,sys
p=pathlib.Path(sys.argv[1]);s=p.read_text()
a="matches!(low,0x003f|0x023f)"
assert s.count(a)==1
p.write_text(s.replace(a,"matches!(low,0x003e|0x023f)"))
PY
if verus --output-json --crate-type=lib --edition=2024 --verify-only-module float_parse::binary80 \
    --verify-function masked_reduced_pc_word "$d/standalone.rs" >"$d/proof-mask.json" 2>&1; then
    echo 'unmasked-control mutation unexpectedly verified' >&2
    exit 1
fi
grep -q 'postcondition not satisfied' "$d/proof-mask.json"
