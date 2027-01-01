#!/usr/bin/env bash
# Each prefix identifies a difference-table row. The x86-64 binary80 variants
# which now follow musl must pass for both providers.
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
cases=(M02 M05 M06 M19 M22 M23 M25 M26 M31 M32 M33 M34 M27 M27_users M27_double M27_long)
if [[ $(uname -m) == aarch64 ]]; then cases+=(M27_quad); fi
cases+=(M105 M105_double M105_long M105_wide M106 M106_double M106_flags M106_scan_flags M106_long M106_wide M107 M107_others
        M36 M38 M41 M41_outside M43 M47 M47_line M49 M51 M52 M54 M55 M56
        M57 M64 M65 M67 M72 M75 M77 M79 M80 M93 M99 M99_valid M101 M104 M108 M108_behind
        M100_repeat M100_end M98_0 M98_1 M98_2 M98_3 M98_4 M98_5)
printf '%s right\n' "${cases[@]}" | diff -u - velc.txt
for variant in "${cases[@]}"; do
    if [[ $(uname -m) == x86_64 && $variant =~ ^(M27_long|M105_long|M106_long)$ ]]; then
        printf '%s right\n' "$variant"
    else
        printf '%s wrong\n' "$variant"
    fi
done >expected.txt
sed -E 's/ wrong signal [0-9]+$/ wrong/' musl.txt | diff -u expected.txt -
while read -r variant _; do
    id=${variant%%_*}
    awk -F'\t' -v id="$id" '$1 == id && $7 == "bug" { found = 1 } END { exit !found }' "$rows" ||
        { echo "$id is not a row with a bug of musl" >&2; exit 1; }
done <velc.txt
echo "PASS bugs of musl: $(wc -l <velc.txt) cases"
