#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
for mode in last offset skip_anchor; do
    root="$t/$mode"; mkdir -p "$root/crates"
    cp -R crates/velc-{ffi,mem,string,ctype,sort,integer,path,math,fnmatch} "$root/crates/"
    source="$root/crates/velc-string/src/wide.rs"
    case $mode in
      last) sed -i 's/let result=unsafe{search::<false>(p,key,Ghost(a))};/let result=unsafe{search::<true>(p,key,Ghost(a))};/' "$source";;
      offset) sed -i 's/let r=unsafe{in_source(p,i,Ghost(a))};/let r=unsafe{in_source(p,i+1,Ghost(a))};/' "$source";;
      skip_anchor) python3 - "$source" <<'PY_MUTATE'
from pathlib import Path
import sys
p=Path(sys.argv[1])
head,tail=p.read_text().split("unsafe fn first_short(",1)
candidate,rest=tail.split("spec fn source_pos",1)
assert candidate.count("if word==head {")==1
p.write_text(head+"unsafe fn first_short("+candidate.replace("if word==head {","if word==head && j!=1 {")+"spec fn source_pos"+rest)
PY_MUTATE
      ;;
    esac
    if cmp -s crates/velc-string/src/wide.rs "$source"; then exit 1; fi
    if verus --output-json --compile --crate-name velc --crate-type lib --edition 2021 \
       -C codegen-units=1 -C opt-level=3 -C panic=abort -C relocation-model=pic \
       -C target-cpu=x86-64 -C force-unwind-tables=no --emit obj \
       "$root/crates/velc-ffi/src/lib.rs" -o "$t/$mode.o" >"$t/$mode.json" 2>"$t/$mode.err"; then
        echo "unexpected verifier success: $mode" >&2; exit 1
    fi
    test ! -e "$t/$mode.o"
    grep -Eq 'postcondition not satisfied|assertion failed|precondition not satisfied|invariant not satisfied' "$t/$mode.err"
    grep -F 'velc-string/src/wide.rs:' "$t/$mode.err" >/dev/null
    python3 - "$t/$mode.json" <<'PY'
import json,sys
d=json.load(open(sys.argv[1]))["verification-results"]
assert d["success"] is False and d["errors"]>0 and d["encountered-vir-error"] is False
PY
    echo "PASS wrong wide search $mode rejected before object emission"
done
