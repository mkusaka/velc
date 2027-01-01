#!/usr/bin/env bash
set -euo pipefail
source tools/env.sh
export PATH=$PWD/tools/with-crates:$PATH
D=$(mktemp -d)
trap 'rm -rf "$D"' EXIT
M=$MUSL_PREFIX/lib
S=$ROOT/target/velc
python3 tests/contracts/table.py --check
cc -nostdinc -isystem abi/musl/include -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c tests/strtod/hex-range-traps.c -o "$D/check.o"
ld -static -z noexecstack -o "$D/musl" "$M/crt1.o" "$D/check.o" "$M/libc.a"
ld -static -z noexecstack -o "$D/velc" "$S/crt1.o" "$D/check.o" "$S/libvelc.a"
ld -pie -z noexecstack --dynamic-linker "$S/libc.so" -o "$D/pie" "$S/Scrt1.o" "$D/check.o" -L"$S" -lc
"$D/musl" >"$D/reference"
"$D/velc" >"$D/static"
"$D/pie" >"$D/owned"
"$M/libc.so" "$D/pie" >"$D/pinned"
for mode in static owned pinned; do diff -u "$D/reference" "$D/$mode"; done
[[ $(wc -l <"$D/reference") == 4608 ]]
echo 'PASS 4608 x87 control, trap/errno, and flag-bank outcomes against musl static and same PIE'
bash tests/musl-bugs/check.sh tools/velc-cc "$MUSL_PREFIX"
VELC_FP_IN_ARCHIVE=1 VELC_ROOT="$ROOT" VELC_TEST_OUT="$D/strtod" bash tests/strtod/check-fast.sh
bash tests/strtod/early-hex80.sh "$S"
VELC_ROOT="$ROOT" VELC_TEST_OUT="$D/wcstof" bash tests/wcstof/gate.sh
bash tests/wcstof/negative.sh
VELC_SCAN_IN_ARCHIVE=1 VELC_ROOT="$ROOT" VELC_TEST_OUT="$D/scan" bash tests/scan-float/portable-check.sh
VELC_ROOT="$ROOT" VELC_TEST_OUT="$D/strtold" bash tests/strtold/portable-check.sh
bash tests/strtod/negative.sh
python3 verification/bounded/trusted/check.py --contracts-only
for mode in correct wrong; do
    args=()
    [[ $mode == correct ]] || args+=(--wrong)
    python3 tests/contracts/run.py --verus "$VERUS_DIR" --lib "$S" --out "$D/$mode" "${args[@]}" scan/scanned_reals
done
