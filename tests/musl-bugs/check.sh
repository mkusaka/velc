#!/usr/bin/env bash
# Every case is wrong in musl and right in velc. Its name is the row of
# docs/porting/musl-differences.tsv, which has the reason why musl is wrong.
# usage: check.sh VELC_CC MUSL_PREFIX
set -euo pipefail
velc=$(realpath -- "$1")
musl=$(realpath -- "$2")
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
rows=$here/../../docs/porting/musl-differences.tsv
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
cd "$out"
"$velc" -std=gnu11 -O1 -w -fno-builtin -c "$here/cases.c" -o cases.o
"$velc" cases.o -o velc
"$musl/bin/musl-gcc" -static -no-pie cases.o -o musl
mkdir a b
(cd a && ../velc) >velc.txt
(cd b && ../musl) >musl.txt
paste velc.txt musl.txt
[[ $(grep -c right velc.txt) == $(wc -l <velc.txt) ]] || { echo "velc is wrong" >&2; exit 1; }
if grep right musl.txt; then echo "musl is right" >&2; exit 1; fi
while read -r id _; do
    awk -F'\t' -v id="$id" '$1 == id && $7 == "bug" { found = 1 } END { exit !found }' "$rows" ||
        { echo "$id is not a row with a bug of musl" >&2; exit 1; }
done <velc.txt
echo "PASS bugs of musl: $(wc -l <velc.txt) cases"
