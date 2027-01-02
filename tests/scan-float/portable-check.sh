#!/usr/bin/env bash
set -euo pipefail
case_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
r=$(realpath "${VELC_ROOT:-$case_dir/../..}")
if [[ -n ${VELC_ENV:-} ]]; then source "$VELC_ENV"; else source "$r/tools/env.sh"; fi
scan=$(realpath "${VELC_SCAN_SOURCE:-$r/crates/velc-scan/src}")
fp=$(realpath "${VELC_FP_SOURCE:-$r/crates/velc-strtod/src}")
elf=$(realpath "${VELC_ELF_DIR:-$r/target/velc}")
musl=${MUSL_PREFIX:?Set MUSL_PREFIX}
src=${LIBC_TEST_ROOT:-${VELC_REFS:-$r/.refs}/libc-test}/src
out=${VELC_TEST_OUT:-$(mktemp -d)}
mkdir -p "$out"; cd "$out"
v=$VERUS_DIR
build() {
    local kind=$1 body=$2
    local -a flags=(--crate-name "velc_$kind" --edition 2024 --crate-type lib -Copt-level=3 -Cpanic=abort -Crelocation-model=pic -Ccodegen-units=1 -Cmetadata=velc --emit=obj "$body/standalone.rs")
    # The bodies that scan trusts are named in static.py, which allows no other.
    strict=(--no-cheating); if [[ $kind == scan ]]; then strict=(); fi
    verus "${strict[@]}" --output-json --compile "${flags[@]}" -o "$kind.o" >"$kind.json"
    velc-with rustc "${flags[@]}" --extern "vstd=$v/libvstd.rlib" -L"dependency=$v" -o "$kind-rustc.o"
    cmp "$kind.o" "$kind-rustc.o"
    velc-with clippy-driver "${flags[@]}" --extern "vstd=$v/libvstd.rlib" -L"dependency=$v" -o "$kind-clippy.o" -Dwarnings
    if [[ ${VELC_SCAN_IN_ARCHIVE:-0} == 1 ]]; then
        cp "$elf/$kind.o" "$kind-archived.o"
        cmp "$kind.o" "$kind-archived.o"
        python3 "$r/verification/static.py" "$kind" "$kind.json"
    fi
}
build scan "$scan"
build strtod "$fp"
readelf -sW strtod.o | grep -E 'GLOBAL +HIDDEN.*__velc_scan_float$' >/dev/null
if [[ $(uname -m) == x86_64 ]]; then
    readelf -sW strtod.o | grep -E 'GLOBAL +HIDDEN.*__velc_scan_float_scaled$' >/dev/null
    nm -u scan.o | grep -E 'U +__velc_scan_float_scaled$' >/dev/null
fi
objs=(scan.o strtod.o)
if [[ ${VELC_SCAN_IN_ARCHIVE:-0} == 1 ]]; then objs=(); fi
cc=$musl/bin/musl-gcc
# Exact decimal x87 guard boundaries: -(h/2 + k/2^69) * 2^-1074.
python3 - <<'PY' > guards.h
for h,k in [(1,32),(1,48),(3,32)]:
    digits=((h << 68)+k)*5**1143
    print(f'"-0.{digits:01143d}",')
PY
# Check the emitted thresholds independently in units of 2^-1139.
python3 - <<'PY'
from fractions import Fraction
with open('guards.h') as rows:
    units = [-Fraction(row.split('"')[1]) * 2**1139 for row in rows]
assert units == [2**64 + 2, 2**64 + 3, 3 * 2**64 + 2], 'wrong x87 guard thresholds'
PY
"$cc" -O2 -fno-pie -ffreestanding -fno-builtin -Werror -Wall -I. -c "$case_dir/differential.c" -o diff.o
"$cc" -static diff.o -o musl
ld -static -z noexecstack -Map=velc.map -o velc "$elf/crt1.o" diff.o "${objs[@]}" "$elf/libvelc.a"
test -z "$(nm -u velc)"
test -z "$(readelf -lW velc | grep -E 'INTERP|DYNAMIC' || :)"
./musl > musl.bin
./velc > velc.bin
python3 "$case_dir/compare.py"

test "$(git -C "$src/.." rev-parse HEAD)" = 18e28496adee3d84fefdda6efcb9c5b8996a2398
git -C "$src/.." diff --quiet HEAD -- src/functional/sscanf.c src/common
"$cc" -Wno-overflow -c -I"$src/common" "$src/functional/sscanf.c" -o upstream-scan.o
"$cc" -c -I"$src/common" "$src/common/print.c" -o upstream-print.o
ld -static -z noexecstack -Map=upstream.map -o upstream "$elf/crt1.o" upstream-scan.o upstream-print.o "${objs[@]}" "$elf/libvelc.a"
./upstream
sha256sum scan.o strtod.o velc.bin
