#!/usr/bin/env bash
# The prefix has the same public headers as musl, and the same of them warn.
# usage: header-list.sh MUSL_INCLUDE VELC_INCLUDE
set -euo pipefail
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
for side in musl velc; do
    dir=$([[ $side == musl ]] && echo "$1" || echo "$2")
    (cd -- "$dir" && find . -name '*.h' ! -path './bits/*' | LC_ALL=C sort) >"$out/$side.list"
    (cd -- "$dir" && grep -r --include='*.h' '^#warning' . | LC_ALL=C sort) >"$out/$side.warnings" || true
done
[[ $(wc -l <"$out/musl.list") -gt 150 && $(wc -l <"$out/musl.warnings") -eq 6 ]]
status=0
diff -u "$out/musl.list" "$out/velc.list" || status=1
diff -u "$out/musl.warnings" "$out/velc.warnings" || status=1
[[ $status == 0 ]] && echo "PASS header list: $(wc -l <"$out/velc.list") headers, 6 warnings"
exit $status
