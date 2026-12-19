#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-loader/src/. "$d/"
for kind in module offset;do
    cp crates/velc-loader/src/relocs.rs "$d/relocs.rs"
    if [[ $kind == module ]];then
        sed -i 's/^    if op==16 \&\& addend==0 {Some(id)}/    if op==16 \&\& addend==0 {Some(value)}/' "$d/relocs.rs"
    else
        sed -i 's/^    else if op==17 {main_tls_offset(value,addend,size)}/    else if op==17 {main_tls_offset(value,0,size)}/' "$d/relocs.rs"
    fi
    if cmp -s crates/velc-loader/src/relocs.rs "$d/relocs.rs";then exit 1;fi
    if verus --verify-only-module relocs --verify-function startup_gd_value --crate-type lib --edition 2024 "$d/standalone.rs" >"$d/log" 2>&1;then
        echo "$kind mutation verified" >&2;exit 1
    fi
    grep -Fq 'postcondition not satisfied' "$d/log" || { cat "$d/log" >&2;exit 1; }
done
# Isolate each changed expression in the function it belongs to. These
# mutations change Rust source only, never ELF files.
for case_id in profile scan relocation;do
    cp crates/velc-loader/src/{binding,relocs}.rs "$d/"
    case "$case_id" in
        profile) mod=binding; fn=startup_tls_profile; expected='postcondition not satisfied' ;;
        scan) mod=binding; fn=tls_candidate; expected='invariant not satisfied' ;;
        relocation) mod=relocs; fn=startup_tls_value; expected='assertion failed' ;;
    esac
    python3 - "$d/$mod.rs" "$case_id" <<'PYCHECK'
from pathlib import Path
import sys
path=Path(sys.argv[1]); text=path.read_text()
change={
    "profile": ("while i<m.count invariant m.tables_valid(),i>=1,", "while i<m.count && i+1<m.count invariant m.tables_valid(),i>=1,"),
    "scan": ("found=Some((Ghost(n),s.value));", "found=Some((Ghost(n),0usize));"),
    "relocation": ("let out=startup_gd_value(op,r.addend,id,value,size);", "let out=startup_gd_value(op,r.addend,id,0,size);"),
}[sys.argv[2]]
old,new=change
assert text.count(old)==1
path.write_text(text.replace(old,new))
PYCHECK
    out="$d/$case_id.o"
    rc=0
    verus --output-json --verify-only-module "$mod" --verify-function "$fn" --compile --emit obj \
        --crate-type lib --edition 2024 "$d/standalone.rs" -o "$out" >"$d/$case_id.json" 2>"$d/$case_id.err" || rc=$?
    test "$rc" = 1
    test ! -e "$out"
    grep -Fq "$expected" "$d/$case_id.err" || { cat "$d/$case_id.err" >&2;exit 1; }
    python3 - "$d/$case_id.json" <<'PYCHECK'
import json,sys
result=json.load(open(sys.argv[1]))["verification-results"]
assert result["errors"]==1 and not result.get("success",False) and not result["encountered-vir-error"], result
PYCHECK
    printf 'PASS %s rejected by %s (exit 1, no object)\n' "$case_id" "$fn"
done
echo 'PASS public startup TLS proof mutations: module ID, symbol offset/addend, profile traversal and named-row provenance'
