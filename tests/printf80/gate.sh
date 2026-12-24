#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(realpath "${VELC_ROOT:-$here/../..}")
if [[ -n ${VELC_ENV:-} ]];then source "$VELC_ENV";else source "$root/tools/env.sh";fi
elf=$(realpath "${VELC_ELF_DIR:-$root/target/velc}")
M=${MUSL_PREFIX:?Set MUSL_PREFIX}
suite=${LIBC_TEST_ROOT:-${VELC_REFS:-$root/.refs}/libc-test}
out=${VELC_TEST_OUT:-$(mktemp -d)}
mkdir -p "$out"; cd "$out"
cc=${CC:-cc}
"$cc" -std=c11 -D_GNU_SOURCE -I"$M/include" -Wall -Wextra -Werror -fno-builtin -O2 -fPIE -c "$here/test.c" -o test.o
ar p "$elf/libvelc.a" stdio.o >member.o
cmp member.o "$elf/stdio.o"
ld -static -z noexecstack -Map=hex80.map -o velc "$elf/crt1.o" test.o "$elf/libvelc.a"
ld -static -z noexecstack -o musl "$M/lib/crt1.o" test.o "$M/lib/libc.a"
test -z "$(nm -u velc)"
test -z "$(readelf -lW velc |grep -E 'INTERP|DYNAMIC' || :)"
grep -q 'libvelc.a(stdio.o)' hex80.map
ld -pie --dynamic-linker "$elf/libc.so" -o velc-pie "$elf/Scrt1.o" test.o -L"$elf" -lc
test "$(readelf -dW velc-pie |grep -c NEEDED)" = 1
readelf -dW velc-pie |grep -F 'Shared library: [libc.so]' >/dev/null
readelf -lW velc-pie |grep -F "Requesting program interpreter: $elf/libc.so]" >/dev/null
for p in musl velc velc-pie; do env -i TZ=UTC0 LC_ALL=C "./$p" >"$p.txt"; done
test "$(wc -l <musl.txt)" = 92160
cmp musl.txt velc.txt
cmp musl.txt velc-pie.txt
[[ $(git -C "$suite" rev-parse HEAD) = 18e28496adee3d84fefdda6efcb9c5b8996a2398 ]]
for t in functional/snprintf common/print; do
  "$cc" -I"$M/include" -I"$suite/src/common" -O2 -fPIE -c "$suite/src/$t.c" -o "$(basename "$t").o"
done
ld -static -o musl-up "$M/lib/crt1.o" snprintf.o print.o "$M/lib/libc.a"
ld -static -o velc-up "$elf/crt1.o" snprintf.o print.o "$elf/libvelc.a"
ld -pie --dynamic-linker "$elf/libc.so" -o velc-up-pie "$elf/Scrt1.o" snprintf.o print.o -L"$elf" -lc
for p in musl-up velc-up velc-up-pie; do env -i TZ=UTC0 LC_ALL=C "./$p" >"$p.out" 2>"$p.err"; done
for p in velc-up velc-up-pie; do cmp musl-up.out "$p.out"; cmp musl-up.err "$p.err"; done
echo 'binary80 printf hex: 92,160 exact guarded static and owned PIE results and untouched upstream snprintf'
