#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(realpath "${VELC_ROOT:-$here/../..}")
if [[ -n ${VELC_ENV:-} ]];then source "$VELC_ENV";else source "$root/tools/env.sh";fi
elf=$(realpath "${VELC_ELF_DIR:-$root/target/velc}")
sdk=$(realpath "${VELC_SDK_HEADERS:-$root/abi/musl/include}")
M=${MUSL_PREFIX:?Set MUSL_PREFIX}
out=${VELC_TEST_OUT:-$(mktemp -d)}
mkdir -p "$out"; cd "$out"
cc=${CC:-cc}
python3 "$here/abi.py" "$M/lib/libc.a" "$elf/libvelc.a" "$M/lib/libc.so" "$elf/libc.so" "$elf/libvelc.so"
ar p "$elf/libvelc.a" velc.o >member.o
cmp member.o "$elf/velc.o"
pair(){
    local n=$1
    shift
    ld -static -z noexecstack -Map="$n.map" -o "$n-velc" "$elf/crt1.o" "$@" "$elf/libvelc.a"
    ld -static -z noexecstack -o "$n-musl" "$M/lib/crt1.o" "$@" "$M/lib/libc.a"
    test -z "$(nm -u "$n-velc")"
    if readelf -lW "$n-velc" |grep -E 'INTERP|DYNAMIC';then return 1;fi
    ld -pie --dynamic-linker "$elf/libc.so" -o "$n-pie" "$elf/Scrt1.o" "$@" -L"$elf" -lc
    test "$(readelf -dW "$n-pie" |grep -c NEEDED)" = 1
    readelf -dW "$n-pie" |grep -F 'Shared library: [libc.so]' >/dev/null
    readelf -lW "$n-pie" |grep -F "Requesting program interpreter: $elf/libc.so]" >/dev/null
    for t in musl velc pie; do env -i LC_ALL=C TZ=UTC0 "./$n-$t" >"$n-$t.txt" 2>"$n-$t.err";done
    for t in velc pie; do cmp "$n-musl.txt" "$n-$t.txt";cmp "$n-musl.err" "$n-$t.err";done
}
"$cc" -std=c11 -I"$M/include" -O2 -Wall -Wextra -Werror -fno-builtin -fPIE -c "$here/matrix.c" -o matrix.o
pair matrix matrix.o
# 2 locales, each 1,114,112 contiguous values + 196,608 plane edges + 65,536
# pseudo-random values + 771 signed-int sequence records.
test "$(wc -c <matrix-musl.txt)" = 2758680
grep -F 'libvelc.a(velc.o)' matrix.map >/dev/null
head -c 1114112 matrix-musl.txt > scalar.bin
echo "0840c2c58ad68fa2dfc7d97b76449d6a24709ca0b695fd567ea7c365ad3cc23c  scalar.bin" | sha256sum -c -
python3 "$here/table.py" scalar.bin expected_cells.rs
cmp "$root/crates/velc-string/src/width_cells.rs" expected_cells.rs
hostinclude=$("$cc" -print-file-name=include)
for mode in iso xopen gnu; do
    case $mode in
       iso) defs=(-DTEST_ISO -U_GNU_SOURCE);;
       xopen) defs=(-D_XOPEN_SOURCE=700);;
       gnu) defs=(-D_GNU_SOURCE);;
    esac
    "$cc" -std=c11 "${defs[@]}" -fPIE -ffreestanding -fno-builtin -nostdinc -isystem "$sdk" -isystem "$hostinclude" -Wall -Wextra -Werror -c "$here/sdk.c" -o "sdk-$mode.o"
    c++ -x c++ -std=c++17 "${defs[@]}" -ffreestanding -fno-builtin -nostdinc -isystem "$sdk" -isystem "$hostinclude" -Wall -Wextra -Werror -fsyntax-only "$here/sdk.c"
    pair "sdk-$mode" "sdk-$mode.o"
done
sha256sum matrix-musl.txt
rm matrix-{musl,velc,pie}.txt scalar.bin
echo 'Native wcwidth/wcswidth: 2,752,512 exact scalar and 1,542 guarded sequence observations, C/C.UTF-8, static and owned PIE'
