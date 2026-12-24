#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cp -R "$ROOT/crates/velc-stdio/src" "$d/src"
where=$(python3 - "$d/src/buffer_math.rs" <<'PY'
from pathlib import Path
import sys
p = Path(sys.argv[1])
s = p.read_text()
anchor = '(left,Some(sent))'
mutant = '(left,Some(sent-1))'
contract = 'r.1.is_some() ==> r.1.unwrap()==sent && r.0>0,'
assert s.count(anchor) == s.count(contract) == 1 and mutant not in s
assert s.index('fn retain_pending(') < s.index(contract) < s.index(anchor)
p.write_text(s.replace(anchor, mutant, 1))
i = s.index(contract)
print(f"{p}:{s.count(chr(10), 0, i) + 1}:{i - s.rfind(chr(10), 0, i)}")
PY
)
test ! -e "$d/mutant.o"
rc=0
verus --crate-name velc_stdio --crate-type lib --edition 2024 -Cpanic=abort \
    -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 -D warnings \
    --compile --emit obj -o "$d/mutant.o" "$d/src/standalone.rs" \
    >"$d/stdout.log" 2>"$d/stderr.log" || rc=$?
if [[ $rc != 1 || -e "$d/mutant.o" ]]; then
    cat "$d/stderr.log" >&2
    exit 1
fi
if ! python3 - "$d/stderr.log" "$where" <<'PY'
from pathlib import Path
import sys
lines = Path(sys.argv[1]).read_text().splitlines()
errors = [i for i,line in enumerate(lines) if line.startswith('error')]
assert [lines[i] for i in errors] == [
    'error: postcondition not satisfied', 'error: aborting due to 1 previous error',
]
i = errors[0]
assert lines[i+1].strip() == '--> ' + sys.argv[2]
assert any('r.1.is_some() ==> r.1.unwrap()==sent && r.0>0' in line for line in lines[i+2:errors[1]])
PY
then
    cat "$d/stderr.log" >&2
    exit 1
fi
printf 'PASS pending suffix source mutation: Verus rc=%s at %s; object absent\n' "$rc" "${where##*/}"
