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
ar p "$elf/libvelc.a" scan.o >member.o
cmp member.o "$elf/scan.o"
for s in mbrtowc mbsinit; do nm -u member.o |grep -E "[[:space:]]U $s$" >/dev/null; done
pair() {
    local t=$1
    shift
    ld -static -z noexecstack -Map="$t.map" -o "$t-velc" "$elf/crt1.o" "$@" "$elf/libvelc.a"
    ld -static -z noexecstack -o "$t-musl" "$M/lib/crt1.o" "$@" "$M/lib/libc.a"
    test -z "$(nm -u "$t-velc")"
    if readelf -lW "$t-velc" |grep -E 'INTERP|DYNAMIC';then return 1;fi
    grep -F 'libvelc.a(scan.o)' "$t.map" >/dev/null
    ld -pie --dynamic-linker "$elf/libc.so" -o "$t-pie" "$elf/Scrt1.o" "$@" -L"$elf" -lc
    test "$(readelf -dW "$t-pie" |grep -c NEEDED)" = 1
    readelf -dW "$t-pie" |grep -F 'Shared library: [libc.so]' >/dev/null
    readelf -lW "$t-pie" |grep -F "Requesting program interpreter: $elf/libc.so]" >/dev/null
    for p in musl velc pie; do env -i TZ=UTC0 LC_ALL=C "./$t-$p" >"$t-$p.txt" 2>"$t-$p.err"; done
    for p in velc pie; do cmp "$t-musl.txt" "$t-$p.txt"; cmp "$t-musl.err" "$t-$p.err"; done
}
"$cc" -std=c11 -D_GNU_SOURCE -I"$M/include" -Wall -Wextra -Werror -fno-builtin -O2 -fPIE -c "$here/matrix.c" -o matrix.o
pair matrix matrix.o
test "$(wc -l <matrix-musl.txt)" = 13464
for arm in musl velc pie; do
    env -i "./matrix-$arm" stack
    for api in scan vscan; do
        env -i "./matrix-$arm" "$api" >"$api-$arm.txt"
        cmp "$api-musl.txt" "$api-$arm.txt"
    done
done
[[ $(git -C "$suite" rev-parse HEAD) = 18e28496adee3d84fefdda6efcb9c5b8996a2398 ]]
git -C "$suite" diff --quiet HEAD --
"$cc" -I"$M/include" -I"$suite/src/common" -O2 -fPIE -c "$suite/src/common/print.c" -o print.o
for t in functional/sscanf functional/fscanf functional/sscanf_long regression/scanf-bytes-consumed regression/scanf-match-literal-eof regression/scanf-nullbyte-char regression/sscanf-eof; do
    a=$(basename "$t")
    "$cc" -I"$M/include" -I"$suite/src/common" -O2 -fPIE -c "$suite/src/$t.c" -o "$a.o"
    if [[ $a == sscanf_long ]]; then
        "$cc" -I"$M/include" -I"$suite/src/common" -O2 -fPIE -c "$suite/src/common/setrlim.c" -o setrlim.o
        pair "$a" "$a.o" print.o setrlim.o
    else
        pair "$a" "$a.o" print.o
    fi
done
echo 'Narrow wide scanf: 13,464 exact guarded rows, native stdin and 16 KiB deep scan; untouched upstream narrow drivers; static and owned PIE'
