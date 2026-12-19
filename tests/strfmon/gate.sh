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
ar p "$elf/libvelc.a" stdio.o >member.o
cmp member.o "$elf/stdio.o"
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
python3 "$here/abi.py" "$M/lib/libc.a" "$elf/libvelc.a" "$M/lib/libc.so" "$elf/libc.so"
if nm -D --defined-only "$elf/libc.so" | grep -E ' __velc_vmon(_l)?$'; then exit 1; fi
sha256sum matrix-musl.txt
hostinclude=$("$cc" -print-file-name=include)
for kind in iso posix; do
    defs=()
    if [[ $kind == posix ]];then defs=(-D_POSIX_C_SOURCE=200809L -DTEST_POSIX);fi
    "$cc" -std=c11 "${defs[@]}" -fPIE -fno-builtin -nostdinc -isystem "$sdk" -isystem "$hostinclude" -Wall -Wextra -Werror -c "$here/sdk.c" -o "sdk-$kind.o"
    c++ -std=c++17 "${defs[@]}" -fno-builtin -nostdinc -isystem "$sdk" -isystem "$hostinclude" -Wall -Wextra -Werror -fsyntax-only "$here/sdk.c"
    pair "sdk-$kind" "sdk-$kind.o"
done
rm matrix-{musl,velc,pie}.txt
echo 'Monetary formatting: 28,672 cases, two locales, four rounding modes, static and owned PIE'
