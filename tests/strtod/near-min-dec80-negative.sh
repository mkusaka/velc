#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cp crates/velc-strtod/src/* "$d/"
python3 - "$d/binary80.rs" <<'PY'
import pathlib,sys
p=pathlib.Path(sys.argv[1]);s=p.read_text()
a="&& e>=-16383 && e<=-16382 && dpos == -4931"
# Preserve the postcondition; mutate only the executable gate.
assert s.count(a)==1
p.write_text(s.replace(a,"&& e>=-16384 && e<=-16382 && dpos == -4931"))
PY
if verus --output-json --crate-type=lib --edition=2024 --verify-only-module float_parse::binary80 \
    --verify-function near_min_dec80_admitted "$d/standalone.rs" >"$d/proof.json" 2>&1; then
    echo 'one-bit subnormal threshold mutation unexpectedly verified' >&2
    exit 1
fi
grep -q 'postcondition not satisfied' "$d/proof.json"
cp crates/velc-strtod/src/binary80.rs "$d/"
python3 - "$d/binary80.rs" <<'PY'
import pathlib,sys
p=pathlib.Path(sys.argv[1]);s=p.read_text()
a="Result80{mant:J,se:sign_exp(negative,16447) as u64}"
assert s.count(a)==1
p.write_text(s.replace(a,"Result80{mant:J,se:sign_exp(negative,16448) as u64}"))
PY
if verus --output-json --crate-type=lib --edition=2024 --verify-only-module float_parse::binary80 \
    --verify-function near_min_dec80_image "$d/standalone.rs" >"$d/proof-mask.json" 2>&1; then
    echo 'one-bit bias mutation unexpectedly verified' >&2
    exit 1
fi
grep -q 'postcondition not satisfied' "$d/proof-mask.json"
