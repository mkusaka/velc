#!/usr/bin/env bash
set -euo pipefail;source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
t=$(mktemp -d);trap 'rm -rf -- "$t"' EXIT;mkdir "$t/crates";cp -R crates/velc-{ffi,mem,string,ctype,sort,integer,path,math,fnmatch} "$t/crates/"
p="$t/crates/velc-sort/src/lib.rs";sed -i 's/if left==0 { return (m,0,false,Ghost(count)); }/if left==0 { return (m,0,true,Ghost(count)); }/' "$p";! cmp -s "$p" crates/velc-sort/src/lib.rs
if verus --compile --crate-name velc --crate-type=lib --edition 2021 --emit=obj -Cpanic=abort "$t/crates/velc-ffi/src/lib.rs" -o "$t/wrong.o" >"$t/log" 2>&1;then echo 'accepted false repair' >&2;exit 1;fi
test ! -e "$t/wrong.o";grep -q 'postcondition not satisfied' "$t/log" || { cat "$t/log";exit 1; }
echo 'PASS adaptive sort live mutation: unfinished insertion cannot be declared ordered'
