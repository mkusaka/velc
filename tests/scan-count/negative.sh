#!/usr/bin/env bash
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
source "$root/tools/env.sh"
d=$(mktemp -d);trap 'rm -rf "$d"' EXIT
for mutant in count lane;do
    cp "$root/crates/velc-stdio/src/"* "$d/"
    if [[ $mutant == count ]];then
        sed -i 's/count_delta(chars,1)/count_delta(chars,encoded)/' "$d/wide_scan.rs"
    else
        sed -i 's/{1=>1,2=>2,0=>4,_=>8}/{1=>1,2=>2,0=>8,_=>8}/' "$d/wide_scan.rs"
    fi
    ! cmp -s "$d/wide_scan.rs" "$root/crates/velc-stdio/src/wide_scan.rs"
    if verus --triggers-mode silent --crate-type lib --crate-name velc_stdio --edition 2024 --verify-module stdio::wide_scan "$d/standalone.rs" >"$d/log" 2>&1;then
        echo "ERROR: accepted scanf $mutant mutation" >&2;exit 1
    fi
    grep -Fq 'postcondition not satisfied' "$d/log"
done
echo 'PASS wide scanf rejects byte-as-character count and 64-bit write to plain %n'
