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
ar p "$elf/libvelc.a" stdio.o >member.o
cmp member.o "$elf/stdio.o"
ld_pair(){
    local p=$1
    shift
    ld -static -z noexecstack -Map="$p.map" -o "$p-velc" "$elf/crt1.o" "$@" "$elf/libvelc.a"
    ld -static -z noexecstack -o "$p-musl" "$M/lib/crt1.o" "$@" "$M/lib/libc.a"
    test -z "$(nm -u "$p-velc")"
    if readelf -lW "$p-velc" |grep -E 'INTERP|DYNAMIC';then return 1;fi
    grep -F 'libvelc.a(stdio.o)' "$p.map" >/dev/null
    ld -pie --dynamic-linker "$elf/libc.so" -o "$p-pie" "$elf/Scrt1.o" "$@" -L"$elf" -lc
    test "$(readelf -dW "$p-pie" |grep -c NEEDED)" = 1
    readelf -dW "$p-pie" |grep -F 'Shared library: [libc.so]' >/dev/null
    readelf -lW "$p-pie" |grep -F "Requesting program interpreter: $elf/libc.so]" >/dev/null
    for q in musl velc pie; do env -i TZ=UTC0 LC_ALL=C "./$p-$q" >"$p-$q.txt" 2>"$p-$q.err"; done
    for q in velc pie; do
        cmp "$p-musl.txt" "$p-$q.txt"
        cmp "$p-musl.err" "$p-$q.err"
    done
}
for p in matrix frontend; do
    "$cc" -std=c11 -D_GNU_SOURCE -I"$M/include" -Wall -Wextra -Werror -fno-builtin -O2 -fPIE -c "$here/$p.c" -o "$p.o"
    ld_pair "$p" "$p.o"
done
test "$(wc -l <matrix-musl.txt)" = 51200
test "$(wc -l <frontend-musl.txt)" = 2
# Candidate-only undefined-control fixtures must never consume an argument
# from these deliberately empty varargs.
for p in velc pie; do env -i TZ=UTC0 LC_ALL=C "./matrix-$p" controls; done
[[ $(git -C "$suite" rev-parse HEAD) = 18e28496adee3d84fefdda6efcb9c5b8996a2398 ]]
git -C "$suite" diff --quiet HEAD --
"$cc" -I"$M/include" -I"$suite/src/common" -O2 -fPIE -c "$suite/src/common/print.c" -o print.o
for t in functional/snprintf regression/printf-fmt-n regression/printf-1e9-oob regression/printf-fmt-g-round regression/printf-fmt-g-zeros; do
    p=$(basename "$t")
    "$cc" -I"$M/include" -I"$suite/src/common" -O2 -fPIE -c "$suite/src/$t.c" -o "$p.o"
    ld_pair "$p" "$p.o" print.o
done
echo 'positional printf: 51,200 exact guarded rows, all narrow sinks and five untouched upstream drivers (static and owned PIE)'
