#!/usr/bin/env bash
# Dynamic calls must be owned by our ELF, not resolved in a host dependency.
set -euo pipefail
source "$(dirname "$0")/../tools/env.sh"
cd "$ROOT"
out=target/tests/leaves
mkdir -p "$out"
musl="$MUSL_PREFIX/bin/musl-gcc"
dso="$ROOT/target/velc/libvelc.so"
flags=(-std=c11 -O2 -Wall -Wextra -Werror -fno-builtin)
"$musl" "${flags[@]}" -DSHARED tests/decomp/smoke.c -o "$out/decomp"
"$MUSL_SO" "$out/decomp" "$dso" "$MUSL_SO" > "$out/decomp.txt"
grep -Fxq 'decompdiff 1200000 calls digest 2991ea464bbb2f96' "$out/decomp.txt"
echo 'PASS IEEE decomposition: 1200000 owned-DSO calls for nextafter, modf and frexp against pinned musl'
"$musl" "${flags[@]}" -DSHARED tests/round/smoke.c -o "$out/round"
"$MUSL_SO" "$out/round" "$dso" "$MUSL_SO" > "$out/round.txt"
grep -Fxq 'rounddiff 969600 calls digest a4db61b15f6caab3' "$out/round.txt"
echo 'PASS IEEE rounding: 969600 owned-DSO calls over four modes, signed zeros, NaNs and saved sticky flags'
"$musl" "${flags[@]}" -DSHARED tests/math/smoke.c -o "$out/ieee"
"$MUSL_SO" "$out/ieee" "$dso" > "$out/ieee.txt"
grep -Fxq 'bitdiff 1024200 calls digest 3b16133c11e8731b' "$out/ieee.txt"
echo 'PASS IEEE bits: 1024200 exact owned-DSO calls including saved x87 and SSE status'
"$musl" "${flags[@]}" tests/ctype/shared.c -o "$out/ctype"
"$MUSL_SO" "$out/ctype" "$dso" >"$out/ctype.txt"
grep -Fx '7710 DSO ownership-checked ctype comparisons' "$out/ctype.txt"
echo 'PASS ctype: C locale EOF and unsigned char, exact result and alias identity'
"$musl" "${flags[@]}" -DVELC_DYNAMIC tests/sort/smoke.c -o "$out/sort-musl"
"${CC:-cc}" "${flags[@]}" -DVELC_DYNAMIC tests/sort/smoke.c -ldl -o "$out/sort-gnu"
"$MUSL_SO" "$out/sort-musl" >"$out/ref.txt"
"$MUSL_SO" "$out/sort-musl" "$dso" >"$out/candidate.txt"
"$out/sort-gnu" "$dso" >"$out/gnu-host.txt"
cmp "$out/ref.txt" "$out/candidate.txt"
cmp "$out/gnu-host.txt" "$out/candidate.txt"
grep -Fx 'qsort and bsearch: 1161905 sorted-record and queried-key checks' "$out/candidate.txt"
echo 'PASS qsort: independent order, permutation, guard and bsearch checks on two loaders'
# The parser comes from the installed library source; this additional test C ABI
# is compiled separately, never added to either production artifact.
verus --output-json --compile --crate-name velc_dir_parse_probe --crate-type lib --edition 2024 \
    -Cpanic=abort -Copt-level=3 -Crelocation-model=static -Ccodegen-units=1 --emit obj -D warnings \
    -o "$out/guard-probe.o" tests/dirfd/guard_probe.rs >"$out/guard-probe.json"
"$musl" "${flags[@]}" -fno-pie -fstack-protector-all -c -o "$out/guard.o" tests/dirfd/guard.c
ld -static -z noexecstack -o "$out/guard" target/velc/crt1.o "$out/guard.o" "$out/guard-probe.o" target/velc/libvelc.a
test -z "$(nm -u "$out/guard")"
"$out/guard"
