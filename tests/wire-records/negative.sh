#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-net_unit/src/. "$d/"
sed -i "s|\.\./\.\./velc-|$ROOT/crates/velc-|" "$d/standalone.rs"
src=crates/velc-net_unit/src/wire_records.rs
for unit in choose_index next_record header_len;do
    case "$unit" in
      choose_index) expr='s/n<i32::from(limit)/n<=i32::from(limit)/';;
      next_record) expr='s/advance(data,length as usize,limit)/advance(data,length as usize+1,limit)/';;
      header_len) expr='s/if question {4}else{10}/if question {4}else{9}/';;
    esac
    sed "$expr" "$src" >"$d/wire_records.rs"
    if cmp -s "$src" "$d/wire_records.rs";then exit 1;fi
    if verus --verify-only-module wire_records --verify-function "$unit" --crate-name velc_net_unit --crate-type lib --edition 2024 "$d/standalone.rs" >"$d/$unit.log" 2>&1;then
        echo "mutant verified: $unit" >&2;exit 1
    fi
    grep -Fq 'postcondition not satisfied' "$d/$unit.log" || { cat "$d/$unit.log" >&2;exit 1; }
done
echo 'Wire record proof: past-last index, wrong fixed header and wrong data advancement rejected'
