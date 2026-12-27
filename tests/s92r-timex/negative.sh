#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
source "$ROOT/verification/stage_sources.sh"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
for mutant in ordinal width; do
    s=$(stage_verifier_sources "$d/$mutant" posix)
    python3 - "$s/checks.rs" "$mutant" <<'PY'
import pathlib, sys
p = pathlib.Path(sys.argv[1])
s = p.read_text()
old, new = {
    'ordinal': ('(159, tx, 0)', '(158, tx, 0)'),
    'width': ('(305, word, tx)', '(305, (clock as u32) as usize, tx)'),
}[sys.argv[2]]
assert s.count(old) == 1
p.write_text(s.replace(old, new, 1))
PY
    rc=0
    verus --compile --crate-name velc_posix --crate-type lib --edition 2024 \
        -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings \
        "$s/standalone.rs" -o "$d/$mutant/invalid.o" >"$d/$mutant/log" 2>&1 || rc=$?
    test "$rc" = 1
    test ! -e "$d/$mutant/invalid.o"
    mapfile -t errors < <(grep '^error:' "$d/$mutant/log" |
        grep -vxF 'error: aborting due to 1 previous error')
    test "${#errors[@]}" = 1
    test "${errors[0]}" = 'error: postcondition not satisfied'
    if [[ $mutant == ordinal ]]; then
        grep -F 'p == (159usize, tx, 0usize)' "$d/$mutant/log"
    else
        grep -F 'p.1 as int - usize::MAX as int - 1 == clock as int' "$d/$mutant/log"
    fi
done
