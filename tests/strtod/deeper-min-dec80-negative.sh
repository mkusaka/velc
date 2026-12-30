#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cp crates/velc-strtod/src/* "$d/"
python3 - "$d/binary80.rs" <<'PY'
import pathlib,sys
p=pathlib.Path(sys.argv[1]);s=p.read_text()
a="&& e>=-16444 && e<=-16384 && dpos>=-4950"
# Preserve the postcondition; mutate only the executable gate.
assert s.count(a)==1
p.write_text(s.replace(a,"&& e>=-16445 && e<=-16384 && dpos>=-4950"))
PY
if verus --output-json --crate-type=lib --edition=2024 --verify-only-module float_parse::binary80 \
    --verify-function deeper_dec80_admitted --compile --emit obj -o "$d/scope.o" "$d/standalone.rs" >"$d/proof.json" 2>&1; then
    echo 'deeper subnormal threshold mutation unexpectedly verified' >&2
    exit 1
fi
grep -q 'postcondition not satisfied' "$d/proof.json"
test ! -e "$d/scope.o"
cp crates/velc-strtod/src/binary80.rs "$d/"
python3 - "$d/binary80.rs" <<'PY'
import pathlib,sys
p=pathlib.Path(sys.argv[1]);s=p.read_text()
a="(1u64<<chop) as i64"
assert s.count(a)==1
p.write_text(s.replace(a,"if chop==3 {16} else {"+a+"}"))
PY
if verus --output-json --crate-type=lib --edition=2024 --verify-only-module float_parse::binary80 \
    --verify-function deeper_dec80_divisor --compile --emit obj -o "$d/divisor.o" "$d/standalone.rs" >"$d/proof-mask.json" 2>&1; then
    echo 'incorrect divisor mutation unexpectedly verified' >&2
    exit 1
fi
grep -q 'postcondition not satisfied' "$d/proof-mask.json"
test ! -e "$d/divisor.o"
echo 'PASS deeper exponent and wrong divisor mutations rejected before object'
