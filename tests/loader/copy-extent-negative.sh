#!/usr/bin/env bash
# Controlled proof-only changes. No test creates or modifies ELF metadata.
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
for kind in app-slot provider-size;do
    mkdir "$d/$kind";cp crates/velc-loader/src/*.rs "$d/$kind/"
    case "$kind" in
        app-slot) mod=relocs;fn=copy_plan;expected='assertion failed' ;;
        provider-size) mod=binding;fn=related;expected='assertion failed' ;;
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
    python3 - "$d/$kind.json" "$d/$kind.err" "$d/$kind/$mod.rs" "$expected" <<'END'
from pathlib import Path
import json,re,sys
report,diagnostic,source,message=sys.argv[1:]
v=json.loads(Path(report).read_text())["verification-results"]
assert not v["encountered-vir-error"] and not v.get("success",False) and v["errors"]==1,v
rows=Path(diagnostic).read_text().splitlines()
pattern=re.compile(r"(?i)^\s*(?:fatal\s+)?error(?:\[[^]]+\])?:")
assert [x for x in rows if pattern.match(x)]==[
    "error: "+message,"error: aborting due to 1 previous error"]
assert sum(bool(re.fullmatch(r"\s+--> "+re.escape(source)+r":\d+:\d+",row)) for row in rows)==1
END
    printf 'PASS COPY %s rejected by %s (exit 1, no object)\n' "$kind" "$fn"
done
