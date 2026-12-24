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
ar p "$elf/libvelc.a" wctype.o >member.o
cmp member.o "$elf/wctype.o"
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
python3 "$here/abi.py" "$elf/libvelc.a" "$elf/libc.so" "$elf/libvelc.so"
"$cc" -O2 -Wall -Wextra -Werror "$here/hosted.c" -o hosted-probe -ldl
./hosted-probe "$elf/libvelc.so"
test "$(wc -c <matrix-musl.txt)" = 189952
sha256sum matrix-musl.txt
rm matrix-{musl,velc,pie}.txt
suite=${LIBC_TEST_ROOT:-${VELC_REFS:-$root/.refs}/libc-test}
test "$(git -C "$suite" rev-parse HEAD)" = 18e28496adee3d84fefdda6efcb9c5b8996a2398
git -C "$suite" diff --quiet HEAD --
test "$(sha256sum "$suite/src/functional/fnmatch.c"|cut -d' ' -f1)" = c91a6b7dce4cd09f52b0fb55ccb8408ef2d8194320732a2e58725929940809e3
"$cc" -I"$M/include" -I"$suite/src/common" -O2 -fno-builtin -fPIE -c "$suite/src/functional/fnmatch.c" -o upstream.o
"$cc" -I"$M/include" -I"$suite/src/common" -O2 -fPIE -c "$suite/src/common/print.c" -o print.o
pair upstream upstream.o print.o
echo 'Native locale fnmatch: exhaustive selected Cartesian C/C.UTF-8/flags fixture and unchanged original upstream'
