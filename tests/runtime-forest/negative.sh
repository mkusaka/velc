#!/bin/bash
set -euo pipefail;source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT";d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
for k in lookup path;do
 mkdir "$d/$k";cp crates/velc-loader/src/*.rs "$d/$k/"
 python3 - "$d/$k/plugins.rs" "$k" <<'PY'
from pathlib import Path as P
import sys
p=P(sys.argv[1]);s=p.read_text();a,b={'lookup':('out[n]=key;Some((out,n+1))','out[n]=key;Some((out,n))'),'path':('append(&mut whole, name, name.len())','append(&mut whole, name, name.len() - 1)')}[sys.argv[2]];assert s.count(a)==1;p.write_text(s.replace(a,b))
PY
 if verus --compile --crate-name velc_loader --crate-type lib --edition 2024 -Cpanic=abort --emit obj -o "$d/$k.o" "$d/$k/standalone.rs" > "$d/$k.log" 2>&1;then exit 1;fi
 test ! -e "$d/$k.o";grep -Eq 'postcondition not satisfied|assertion failed' "$d/$k.log"
done
# These mutations run only the Rust proofs over normal mode/identity values.
for fn in admit_private visible same_file; do
    mkdir "$d/$fn"
    cp crates/velc-loader/src/*.rs "$d/$fn/"
    python3 - "$d/$fn/plugins.rs" "$fn" <<'END'
from pathlib import Path
import sys
p=Path(sys.argv[1]);s=p.read_text();a,b={
    'admit_private':('!no_load(mode) && limit_index(count).is_some()', 'limit_index(count).is_some()'),
    'visible':('{was_global || mode_global(mode)}','{mode_global(mode)}'),
    'same_file':('{saved_dev==device && saved_ino==inode}', '{saved_ino==inode}'),
}[sys.argv[2]]
assert s.count(a)==1
p.write_text(s.replace(a,b))
END
    rc=0
    verus --output-json --compile --emit obj --crate-name velc_loader --crate-type lib --edition 2024 -Cpanic=abort \
        --verify-only-module dynapi::plugins --verify-function "$fn" -o "$d/$fn.o" "$d/$fn/standalone.rs" \
        >"$d/$fn.json" 2>"$d/$fn.err" || rc=$?
    test "$rc" = 1
    test ! -e "$d/$fn.o"
    grep -Fq 'postcondition not satisfied' "$d/$fn.err" || { cat "$d/$fn.err" >&2; exit 1; }
    python3 - "$d/$fn.json" <<'END'
import json,sys
v=json.load(open(sys.argv[1]))["verification-results"]
assert not v["encountered-vir-error"] and not v.get("success",False) and v["errors"]>0,v
END
    printf 'PASS %s mode/identity mutation rejected (exit 1, no object)\n' "$fn"
done
echo 'PASS runtime graph proof controls: lost provider, sibling pathname, NOLOAD, monotone visibility and inode identity mutations refused before object emission'
