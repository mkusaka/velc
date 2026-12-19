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
echo 'PASS public startup TLS proof mutations: module ID and symbol offset/addend'
