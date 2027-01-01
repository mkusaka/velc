#!/usr/bin/env bash
set -euo pipefail
source tools/env.sh
source_dir=$PWD/tests/strtod
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
cd "$out"
"$MUSL_PREFIX/bin/musl-gcc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fno-pie \
    -c "$source_dir/ring-witness.c" -o witness.o
"$MUSL_PREFIX/bin/musl-gcc" -static -no-pie witness.o -o musl
ld -static -z noexecstack -o velc "$ROOT/target/velc/crt1.o" witness.o "$ROOT/target/velc/libvelc.a"
python3 - <<'PY' >cases
import sys
sys.set_int_max_str_digits(0)
q = 2**63 + 2
mid = (2*q+1) * 5**16446
pad = 18405 - len(str(mid))
assert pad > 0
for delta in (-1, 0, 1):
    print(f'{mid * 10**pad + delta}e{-16446-pad}!')
PY
for side in musl velc; do
    time "./$side" <cases >"$side.txt"
    awk -v side="$side" '{ print "WITNESS", side, NR-2, $0 } END { if(NR!=3) exit 1 }' "$side.txt"
done
