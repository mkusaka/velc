#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
for mode in hard-error terminator; do
    f="$d/$mode"
    mkdir "$f"
    cp crates/velc-netdb/src/*.rs "$f/"
    line=$(python3 - "$f/hostent.rs" "$mode" <<'PY'
from pathlib import Path
import sys
p=Path(sys.argv[1]); txt=p.read_text()
old,mutant,spec={
 "hard-error": ("        Err(_) => ReverseDecision::System,\n    }\n}",
                "        Err(_) => ReverseDecision::Numeric,\n    }\n}",
                "    ensures r == match local {"),
 "terminator": ("            return Some(at);\n", "            return Some(at - 1);\n",
                "        r.is_some() ==> 0 < r.unwrap() < bytes.len()"),
}[sys.argv[2]]
assert txt.count(old)==txt.count(spec)==1 and mutant not in txt
p.write_text(txt.replace(old,mutant,1))
print(txt.count("\n",0,txt.index(spec))+1)
PY
)
    r=0
    verus --no-cheating --output-json --multiple-errors 0 --compile --emit=obj \
        --crate-name velc_netdb --crate-type lib --edition 2024 -Cpanic=abort \
        -Copt-level=3 -Crelocation-model=pic -Ccodegen-units=1 -D warnings \
        "$f/standalone.rs" -o "$f/mutant.o" >"$f/report" 2>"$f/diagnostic" || r=$?
    [[ $r == 1 && ! -e "$f/mutant.o" ]]
    python3 - "$f" "$line" <<'PY'
from pathlib import Path
import re,json,sys
p,line=Path(sys.argv[1]),sys.argv[2]
j=json.loads((p/'report').read_text())['verification-results']
assert j['errors']==1 and not j['success'] and not j['encountered-vir-error']
rows=(p/'diagnostic').read_text().splitlines()
pattern=re.compile(r'(?i)(?<![A-Za-z0-9_])(?:fatal\s+)?error(?:\[[^]]+\])?:')
primary="error: postcondition not satisfied"
assert [l for l in rows if pattern.search(l)]==[primary,"error: aborting due to 1 previous error"]
i=rows.index(primary)
assert re.fullmatch(r'\s+--> '+re.escape(str(p/'hostent.rs'))+r':'+line+r':\d+',rows[i+1])
PY
    printf 'PASS reverse hostent %s mutation: exact proof rejection, no object\n' "$mode"
done
