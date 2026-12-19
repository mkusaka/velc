#!/usr/bin/env bash
# Controlled proof-only changes. No test creates or modifies ELF metadata.
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
for kind in app-slot provider-size;do
    mkdir "$d/$kind";cp crates/velc-loader/src/*.rs "$d/$kind/"
    case "$kind" in
        app-slot) mod=relocs;fn=copy_plan;expected='assertion failed'; col=16; witness='assert(super::binding::object_slot(*app,id,d) && super::binding::object_slot(*provider,source_slot,s));' ;;
        provider-size) mod=binding;fn=related;expected='assertion failed'; col=32; witness='proof { assert(object_slot(*m,i,x)); }' ;;
    esac
    python3 - "$d/$kind/$mod.rs" "$kind" <<'END'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text();a,b={
    'app-slot':('object(app,id)', 'object(app,id.saturating_add(1))'),
    'provider-size':('let Some(x)=(unsafe {object_value(m,&s,name)}) else {return None;};',
                     'let shorter=Sym{size:s.size-1,..s};let Some(x)=(unsafe {object_value(m,&shorter,name)}) else {return None;};'),
}[sys.argv[2]]
assert s.count(a)==1
p.write_text(s.replace(a,b))
END
    rc=0
    verus --multiple-errors 0 --output-json --compile --emit obj --crate-name velc_loader --crate-type lib --edition 2024 -Cpanic=abort \
        --verify-only-module "$mod" --verify-function "$fn" -o "$d/$kind.o" "$d/$kind/standalone.rs" \
        >"$d/$kind.json" 2>"$d/$kind.err" || rc=$?
    test "$rc" = 1
    test ! -e "$d/$kind.o"
    python3 - "$d/$kind.json" "$d/$kind.err" "$d/$kind/$mod.rs" "$expected" "$witness" "$col" <<'END'
from pathlib import Path
import json,re,sys
report,diagnostic,source,message,witness,col=sys.argv[1:]
v=json.loads(Path(report).read_text())["verification-results"]
assert not v["encountered-vir-error"] and not v.get("success",False) and v["errors"]==1,v
rows=Path(diagnostic).read_text().splitlines()
location=[i for i,row in enumerate(Path(source).read_text().splitlines(),1) if row.strip()==witness]
assert len(location)==1
expected=f"--> {source}:{location[0]}:{col}"
primary="error: "+message
pattern=re.compile(r"(?i)(?<![A-Za-z0-9_])(?:fatal\s+)?error(?:\[[^]]+\])?:")

def exact(transcript):
    errors=[(i,text) for i,text in enumerate(transcript) if pattern.search(text)]
    if [text for _,text in errors]!=[primary,"error: aborting due to 1 previous error"]:
        return False
    i,_=errors[0]
    return (i+3<len(transcript) and transcript[i+1].strip()==expected
            and transcript[i+2].strip()=="|"
            and transcript[i+3].partition("|")[0].strip()==str(location[0])
            and transcript[i+3].partition("|")[2].strip()==witness)

assert exact(rows), diagnostic
i=rows.index(primary)
synthetic=(
    rows+["source.c:4:8: error: unexpected GCC failure"],
    rows+["error[E0308]: unexpected Rust failure"],
    rows[:i]+[primary]+rows[i:],
    rows[:i+1]+[rows[i+1].replace(f":{col}",":99")]+rows[i+2:],
    rows[:i+3]+[rows[i+3]+" extra"]+rows[i+4:],
)
assert all(not exact(row) for row in synthetic)
END
    printf 'PASS COPY %s rejected by %s (exit 1, no object)\n' "$kind" "$fn"
done
