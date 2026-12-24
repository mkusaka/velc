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
"$cc" -DHOSTED -O2 -Wall -Wextra -Werror "$here/matrix.c" -o matrix-host -ldl -pthread
env -i LC_ALL=C ./matrix-host "$elf/libvelc.so" >matrix-host.txt
cmp matrix-musl.txt matrix-host.txt
test "$(wc -c <matrix-musl.txt)" = 15360
sha256sum matrix-musl.txt
echo 'ctype ABI tables: every raw slot, stable pointer identity in four locale/thread states, static/owned PIE/hosted'
python3 "$here/abi.py" "$M/lib/libc.a" "$elf/libvelc.a" "$M/lib/libc.so" "$elf/libc.so" "$elf/libvelc.so"
test -z "$(nm -D --undefined-only "$elf/libvelc.so")"
if readelf -dW "$elf/libvelc.so" | grep -F '(NEEDED)';then exit 1;fi
for bin in "$elf/libvelc.so" "$elf/libc.so" matrix-velc; do
  readelf -lW "$bin" | grep -F 'GNU_RELRO' >/dev/null
  objdump -t "$bin" | grep -E '\.data\.rel\.ro.*_4velc5ctype5table1[MUL]$' | cut -c1-100 >table-relro.txt
  test "$(wc -l <table-relro.txt)" = 3
done
