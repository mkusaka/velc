#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
cp -L crates/velc-strtod/src/* "$d/"
flags=(--crate-name velc_strtod --crate-type lib --edition 2024 -Cpanic=abort
       -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 --emit obj -D warnings)
for mode in first keep drop; do
    cp crates/velc-strtod/src/lib.rs "$d/"
    line=$(
        python3 - "$d/lib.rs" "$mode" <<'PY'
from pathlib import Path
import sys

path = Path(sys.argv[1])
source = path.read_text()
fn, old, wrong, clauses = {
    "first": ("lexer_first_nonzero", "{ cursor }", "{ cursor ^ 1 }",
              ("    ensures first==cursor",)),
    "keep": ("lexer_generic_keep", "    lexer_keep_digit(kept,limit)\n",
             # It breaks both clauses, and the solver may name either.
             "    kept\n", ("    ensures kept<next<=limit,",
                          "        lexer_significant_ordinal(next,_removed)==lexer_significant_ordinal(kept,_removed)+1\n")),
    "drop": ("lexer_drop_digit", "removed.wrapping_add(1),sticky | (digit!=0)",
             "removed.wrapping_add(2),sticky | (digit!=0)",
             ("        removed<i64::MAX ==> next.0 as int==removed as int+1,",)),
}[sys.argv[2]]
if (source.count("fn " + fn + "(") != 1 or source.count(old) != 1
        or any(source.count(c) != 1 for c in clauses) or wrong in source):
    raise SystemExit("ambiguous lexical origin/ordinal mutant")
path.write_text(source.replace(old, wrong))
print("|".join(str(source[:source.index(c)].count("\n") + 1) for c in clauses))
PY
    )
    test ! -e "$d/$mode.o"
    rc=0
    verus --no-cheating --multiple-errors 0 --compile "${flags[@]}" \
        "$d/standalone.rs" -o "$d/$mode.o" >"$d/$mode.out" 2>"$d/$mode.err" || rc=$?
    if [[ $rc != 1 ]] || [[ -e "$d/$mode.o" ]] || ! python3 - \
        "$d/$mode.err" "$d/$mode.out" "$d/lib.rs" "$line" <<'PY'
from pathlib import Path
import re
import sys

err, out = (Path(p).read_text() for p in sys.argv[1:3])
expected = re.escape(sys.argv[3]) + ":(?:" + sys.argv[4] + r"):\d+"
errors = re.findall(r"^error: .+$", err, re.M)
if errors != ["error: postcondition not satisfied", "error: aborting due to 1 previous error"]:
    sys.exit("not exactly one intended proof error")
if not re.search(r"^error: postcondition not satisfied\n\s*--> " + expected + r"$", err, re.M):
    sys.exit("postcondition diagnostic did not point to the intended source line")
if not re.search(r"^verification results:: \d+ verified, 1 errors$", out, re.M):
    sys.exit("missing verification summary for the actual failure")
PY
    then
        cat "$d/$mode.out" "$d/$mode.err" >&2
        echo "expected one lexical $mode contract failure and no object" >&2
        exit 1
    fi
done
echo 'PASS incorrect first cursor and omitted/doubled significant ordinal steps rejected before object'
