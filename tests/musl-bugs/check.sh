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
cases=(M02 M05 M06 M19 M22 M23 M25 M26 M31 M32 M33 M34 M27 M27 M27 M27)
if [[ $(uname -m) == aarch64 ]]; then cases+=(M27); fi
cases+=(M105 M105 M105 M105 M106 M106 M106 M106 M106 M106 M107 M107
        M36 M38 M41 M41 M43 M47 M47 M49 M51 M52 M54 M55 M56
        M57 M64 M65 M67 M72 M75 M77 M79 M80 M93 M99 M99 M101 M104 M108 M108
        M100 M100 M98 M98 M98 M98 M98 M98)
printf '%s right\n' "${cases[@]}" | diff -u - velc.txt
printf '%s wrong\n' "${cases[@]}" >expected.txt
sed -E 's/ wrong signal [0-9]+$/ wrong/' musl.txt | diff -u expected.txt -
while read -r id _; do
    awk -F'\t' -v id="$id" '$1 == id && $7 == "bug" { found = 1 } END { exit !found }' "$rows" ||
        { echo "$id is not a row with a bug of musl" >&2; exit 1; }
done <velc.txt
echo "PASS bugs of musl: $(wc -l <velc.txt) cases"
