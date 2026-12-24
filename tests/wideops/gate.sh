#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(realpath "${VELC_ROOT:-$here/../..}")
if [[ -n ${VELC_ENV:-} ]];then source "$VELC_ENV";else source "$root/tools/env.sh";fi
elf=$(realpath "${VELC_ELF_DIR:-$root/target/velc}")
sdk=$(realpath "${VELC_SDK_HEADERS:-$root/abi/musl/include}")
M=${MUSL_PREFIX:?Set MUSL_PREFIX}
out=${VELC_TEST_OUT:-$(mktemp -d)}
suite=${LIBC_TEST_ROOT:-${VELC_REFS:-$root/.refs}/libc-test}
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
test "$(wc -l <matrix-musl.txt)" = 17750
grep -F 'libvelc.a(velc.o)' matrix.map >/dev/null
[[ $(git -C "$suite" rev-parse HEAD) = 18e28496adee3d84fefdda6efcb9c5b8996a2398 ]]
git -C "$suite" diff --quiet HEAD --
"$cc" -I"$M/include" -I"$suite/src/common" -O2 -fPIE -c "$suite/src/common/print.c" -o print.o
for t in functional/wcsstr regression/wcsstr-false-negative regression/wcsncpy-read-overflow; do
    n=$(basename "$t")
    "$cc" -I"$M/include" -I"$suite/src/common" -O2 -fPIE -c "$suite/src/$t.c" -o "$n.o"
    pair "$n" "$n.o" print.o
done
hostinclude=$("$cc" -print-file-name=include)
for mode in iso posix; do
    defs=()
    if [[ $mode == posix ]];then defs=(-D_POSIX_C_SOURCE=200809L);fi
    "$cc" -std=c11 "${defs[@]}" -fPIE -ffreestanding -fno-builtin -nostdinc -isystem "$sdk" -isystem "$hostinclude" -Wall -Wextra -Werror -c "$here/sdk.c" -o "sdk-$mode.o"
    c++ -x c++ -std=c++17 "${defs[@]}" -ffreestanding -fno-builtin -nostdinc -isystem "$sdk" -isystem "$hostinclude" -Wall -Wextra -Werror -fsyntax-only "$here/sdk.c"
    pair "sdk-$mode" "sdk-$mode.o"
done
echo 'Native six wide concatenation/span/token APIs: 17,750 exact guarded rows, three untouched wide regressions, ISO and POSIX project SDK static and owned PIE'
