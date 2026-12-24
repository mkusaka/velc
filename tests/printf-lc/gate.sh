#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(realpath "${VELC_ROOT:-$here/../..}")
if [[ -n ${VELC_ENV:-} ]];then source "$VELC_ENV";else source "$root/tools/env.sh";fi
elf=$(realpath "${VELC_ELF_DIR:-$root/target/velc}")
M=${MUSL_PREFIX:?Set MUSL_PREFIX}
out=${VELC_TEST_OUT:-$(mktemp -d)}
mkdir -p "$out"; cd "$out"
cc=${CC:-cc}
ar p "$elf/libvelc.a" stdio.o >member.o
cmp member.o "$elf/stdio.o"
"$cc" -std=c11 -D_GNU_SOURCE -I"$M/include" -Wall -Wextra -Werror -fno-builtin -O2 -fPIE -c "$here/matrix.c" -o matrix.o
ld -static -z noexecstack -Map=velc.map -o velc "$elf/crt1.o" matrix.o "$elf/libvelc.a"
ld -static -z noexecstack -o musl "$M/lib/crt1.o" matrix.o "$M/lib/libc.a"
test -z "$(nm -u velc)"
if readelf -lW velc |grep -E 'INTERP|DYNAMIC';then exit 1;fi
grep -F 'libvelc.a(stdio.o)' velc.map >/dev/null
ld -pie --dynamic-linker "$elf/libc.so" -o pie "$elf/Scrt1.o" matrix.o -L"$elf" -lc
test "$(readelf -dW pie |grep -c NEEDED)" = 1
readelf -dW pie |grep -F 'Shared library: [libc.so]' >/dev/null
readelf -lW pie |grep -F "Requesting program interpreter: $elf/libc.so]" >/dev/null
for q in musl velc pie; do env -i TZ=UTC0 LC_ALL=C "./$q" >"$q.txt" 2>"$q.err"; done
for q in velc pie; do
    cmp musl.txt "$q.txt"
    cmp musl.err "$q.err"
done
test "$(wc -l <musl.txt)" = 10812
echo 'narrow wide-character printf: 10,812 exact guarded C/C.UTF-8 rows and NUL/count checks in native static and owned PIE'
