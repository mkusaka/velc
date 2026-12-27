#!/bin/bash
set -euo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd);cd "$root"
d=$(mktemp -d); trap 'rm -rf "$d"' EXIT
for cfg in 'velc direct pool' 'direct pool direct';do
 read -r arch wrong real <<<"$cfg"
 set +e;bash tests/allocator-map-reuse/check.sh "target/$arch" "$wrong" >"$d/out" 2>&1;rc=$?;set -e
 test "$rc" = 65;grep -Fxq "declared allocator policy $wrong disagrees with linked member $real" "$d/out"
done
echo 'PASS both allocator configuration inversions rejected against actual linked members'
