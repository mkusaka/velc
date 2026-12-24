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
for t in velc wctype dup; do
    ar p "$elf/libvelc.a" "$t.o" >member.o
    cmp member.o "$elf/$t.o"
done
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
test "$(wc -l <matrix-musl.txt)" = 37824
for t in velc wctype dup; do grep -F "libvelc.a($t.o)" matrix.map >/dev/null;done
for t in musl velc pie; do env -i "./matrix-$t" oom;done
[[ $(git -C "$suite" rev-parse HEAD) = 18e28496adee3d84fefdda6efcb9c5b8996a2398 ]]
git -C "$suite" diff --quiet HEAD --
"$cc" -I"$M/include" -I"$suite/src/common" -O2 -fPIE -c "$suite/src/common/print.c" -o print.o
for t in functional/wcsstr regression/wcsstr-false-negative regression/wcsncpy-read-overflow; do
    n=$(basename "$t")
    "$cc" -I"$M/include" -I"$suite/src/common" -O2 -fPIE -c "$suite/src/$t.c" -o "$n.o"
    pair "$n" "$n.o" print.o
done
hostinclude=$("$cc" -print-file-name=include)
"$cc" -std=c11 -D_GNU_SOURCE -fPIE -ffreestanding -fno-builtin -nostdinc -isystem "$sdk" -isystem "$hostinclude" -Wall -Wextra -Werror -c "$here/sdk.c" -o sdk.o
c++ -x c++ -std=c++17 -D_GNU_SOURCE -ffreestanding -fno-builtin -nostdinc -isystem "$sdk" -isystem "$hostinclude" -Wall -Wextra -Werror -fsyntax-only "$here/sdk.c"
pair sdk sdk.o
echo 'Wide collation, case and duplication: 37,824 exact guarded records, allocator ENOMEM, three untouched regressions, project SDK both static and owned PIE'
