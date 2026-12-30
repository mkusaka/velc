#!/usr/bin/env bash
set -eu
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cp -R crates/velc-net_unit/src/. "$d"
sed -i "s|\.\./\.\./velc-|$ROOT/crates/velc-|" "$d/standalone.rs"
for unit in query_fields time_id plain finish_packet;do
 case "$unit" in
 query_fields) from='cap<wire+16';to='cap<=wire+16';;
 time_id) from='v+v/65536';to='v+v/32768';;
 plain) from='q\[12\]=len';to='q[12]=0';;
 finish_packet) from='q\[3\]=32';to='q[3]=0';;
 esac
 sed "s|$from|$to|" crates/velc-net_unit/src/query.rs >"$d/query.rs"
 if cmp -s "$d/query.rs" crates/velc-net_unit/src/query.rs;then exit 1;fi
 if verus --verify-only-module query --verify-function "$unit" --compile --crate-name velc_net_unit --crate-type lib --edition 2024 -Cpanic=abort --emit obj -o "$d/wrong.o" "$d/standalone.rs" >"$d/report" 2>&1;then exit 1;fi
 grep -q 'postcondition not satisfied' "$d/report";test ! -e "$d/wrong.o"
 echo "PASS query image: $unit mutant rejected at postcondition, no object"
done
