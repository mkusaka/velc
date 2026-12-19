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
python3 "$here/names-abi.py" "$M/lib/libc.a" "$elf/libvelc.a" "$M/lib/libc.so" "$elf/libc.so"
ar p "$elf/libvelc.a" net.o >member.o
cmp member.o "$elf/net.o"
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
"$cc" -std=c11 -I"$M/include" -O2 -Wall -Wextra -Werror -fno-builtin -fPIE -c "$here/names-matrix.c" -o matrix.o
pair matrix matrix.o
test "$(wc -c <matrix-musl.txt)" -gt 1600000
grep -F 'libvelc.a(net.o)' matrix.map >/dev/null
grep -E '\((dn_expand|dn_skipname|ns_name_uncompress)\)' matrix.map >/dev/null
hostinclude=$("$cc" -print-file-name=include)
"$cc" -std=c11 -fPIE -ffreestanding -fno-builtin -nostdinc -isystem "$sdk" -isystem "$hostinclude" -Wall -Wextra -Werror -c "$here/names-sdk.c" -o sdk.o
c++ -x c++ -std=c++17 -ffreestanding -fno-builtin -nostdinc -isystem "$sdk" -isystem "$hostinclude" -Wall -Wextra -Werror -fsyntax-only "$here/names-sdk.c"
pair sdk sdk.o
echo "81c26ee0a8125c7463f9cf228b420971d3cab17e718f186fe38e97ef3cf6589c  matrix-musl.txt" | sha256sum -c -
sha256sum matrix-musl.txt
rm matrix-{musl,velc,pie}.txt
echo 'In-memory wire labels only: 16,388 cases, each tested through expansion and size_t wrapper, paired static and owned PIE'
