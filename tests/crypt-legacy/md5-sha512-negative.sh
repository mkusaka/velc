#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
scratch=$(mktemp -d); trap 'rm -rf -- "$scratch"' EXIT
for probe in md5-pad md5-layout sha512-pad sha512-schedule sha512-rounds; do
    family=${probe%%-*}
    stage="$scratch/$probe"; mkdir "$stage"; cp crates/velc-crypt"$family"/src/*.rs "$stage/"
    observation=$(python3 - "$probe" "$stage" <<'PY'
from pathlib import Path
import sys
file,old,new,contract={
 "md5-pad":("legacy.rs", "(slot, slot >= 56)", "(slot, slot > 56)", "r.1 == (r.0 >= 56),"),
 "md5-layout":("legacy.rs", "(4 + salt, 26 + salt)", "(4 + salt, 25 + salt)", "r.1 == r.0 + 22"),
 "sha512-pad":("standalone.rs", "(start, start > 112)", "(start, start >= 112)", "p.1 == (p.0 > 112),"),
 "sha512-schedule":("standalone.rs", "(i - 2, i - 7, i - 15, i - 16)", "(i - 3, i - 7, i - 15, i - 16)", "p.0 == i - 2,"),
 "sha512-rounds":("legacy.rs", "Some(1000)", "Some(1001)", "r.unwrap()==if parsed < 1000 {1000usize}else{parsed},"),
}[sys.argv[1]]
p=Path(sys.argv[2])/file; s=p.read_text()
assert s.count(old)==1 and new not in s and s.count(contract)==1
p.write_text(s.replace(old,new))
print(f'{file}:{s[:s.index(contract)].count(chr(10))+1}:')
PY
    )
    test ! -e "$stage/rejected.o"
    rc=0
    verus --no-cheating --compile --crate-name "velc_crypt$family" --crate-type lib --edition 2024 \
        -Cpanic=abort -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj \
        -D warnings --multiple-errors 0 "$stage/standalone.rs" -o "$stage/rejected.o" >"$stage/log" 2>&1 || rc=$?
    test "$rc" = 1; test ! -e "$stage/rejected.o"
    test "$(grep -c '^error: postcondition not satisfied' "$stage/log")" = 1
    test "$(grep -c '^error: ' "$stage/log")" = 2
    grep -F -- "$observation" "$stage/log" | grep -F ' --> '
    echo "legacy $probe: intended postcondition rejected; no object"
done
