#!/bin/bash
set -euo pipefail;source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
for k in bfs children;do
 mkdir "$d/$k";cp crates/velc-loader/src/*.rs "$d/$k/"
 python3 - "$d/$k/plugins.rs" "$k" <<'END'
from pathlib import Path as P
import sys
p=P(sys.argv[1]);a,b=('Some((b,n+1))','Some((b,n))') if sys.argv[2]=='bfs' else ('if v!=usize::MAX && !seen_before(order,pos,v)','if v!=usize::MAX && false && !seen_before(order,pos,v)')
s=p.read_text();assert s.count(a)==1;p.write_text(s.replace(a,b))
END
 if verus --compile --crate-name velc_loader --crate-type lib --edition 2024 -Cpanic=abort --emit obj -o "$d/$k.o" "$d/$k/standalone.rs" >"$d/$k.log" 2>&1;then exit 1;fi
 test ! -e "$d/$k.o";grep -Eq 'postcondition not satisfied|invariant not satisfied' "$d/$k.log"
done
for kind in rotated-child-order ignored-terminator; do
    mkdir "$d/$kind"
    cp crates/velc-loader/src/*.rs "$d/$kind/"
    python3 - "$d/$kind/plugins.rs" "$kind" <<'END'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text();a,b={
    'rotated-child-order':('let k=children[i];','let k=children[(i+1)%8];'),
    'ignored-terminator':('if k==u8::MAX {return Some((order,end));}','if k==u8::MAX {i+=1;continue;}'),
}[sys.argv[2]]
assert s.count(a)==1
p.write_text(s.replace(a,b))
END
    rc=0
    verus --output-json --compile --emit obj --crate-name velc_loader --crate-type lib --edition 2024 -Cpanic=abort \
        --verify-only-module dynapi::plugins --verify-function scope_expand -o "$d/$kind.o" "$d/$kind/standalone.rs" \
        >"$d/$kind.json" 2>"$d/$kind.err" || rc=$?
    test "$rc" = 1
    test ! -e "$d/$kind.o"
    if ! grep -Eq 'postcondition not satisfied|invariant not satisfied' "$d/$kind.err"; then
        cat "$d/$kind.err" >&2; exit 1
    fi
    python3 - "$d/$kind.json" <<'END'
import json,sys
v=json.load(open(sys.argv[1]))["verification-results"]
assert not v["encountered-vir-error"] and not v.get("success",False) and v["errors"]>0,v
END
    printf 'PASS %s rejected by scope_expand (exit 1, no object)\n' "$kind"
done
echo 'PASS startup DAG proof controls: dropped BFS insertion, unchecked child order, rotated handle order and ignored terminator rejected before any object'
