#!/usr/bin/env bash
set -euo pipefail
root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
if [[ -n ${VELC_ENV:-} ]];then source "$VELC_ENV";else source "$root/tools/env.sh";fi
d=$(mktemp -d)
trap 'rm -rf "$d"' EXIT
cp -R "$root/crates/velc-stdio/src/." "$d/"
opts=(--edition 2024 --crate-name velc_stdio --crate-type lib)
v="float80_decimal.rs"
cd "$d"
cp "$v" pristine
for rule in cut seed; do
 cp pristine "$v"
 if [[ $rule == cut ]];then
   sed -i 's/if form==b\x27f\x27 {p+exp+1}/if form==b\x27f\x27 {p+exp}/' "$v"
 else
   sed -i 's/^{ sig\&0x7_ffff_ffff!=0 }/{ sig\&0x3_ffff_ffff!=0 }/' "$v"
 fi
 ! cmp -s pristine "$v" || exit 99
 if verus "${opts[@]}" standalone.rs >"$rule.log" 2>&1; then echo "mutation accepted: $rule" >&2; exit 1; fi
 grep -Fq 'postcondition not satisfied' "$rule.log"
done
echo 'actual precision-cut and x87 seed-flag proof mutations rejected'
