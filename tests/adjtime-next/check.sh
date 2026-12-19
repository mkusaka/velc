#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
c=$(realpath "${1:?candidate directory}")
w=$(mktemp -d); trap 'rm -rf -- "$w"' EXIT
export VELC_OUT="$c"
# Existing fixture calls adjtime only with NULL input.
bash tools/velc-cc -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -c tests/adjtime-next/query.c -o "$w/query.o"
"$MUSL_PREFIX/bin/musl-gcc" -static -no-pie "$w/query.o" -o "$w/reference"
bash tools/velc-cc -Wl,-Map="$w/owned.map" "$w/query.o" -o "$w/owned"
grep -Fq 'libvelc.a(posix.o)' "$w/owned.map"
for name in reference owned; do
  env -i LC_ALL=C timeout 10 "$w/$name" >"$w/$name.out" 2>"$w/$name.err"
  test ! -s "$w/$name.err"
  printf 'PASS adjtime read-only query, normalized optional output and redzones\n' | cmp - "$w/$name.out"
done
cmp "$w/reference.out" "$w/owned.out"
