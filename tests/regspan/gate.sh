#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(realpath "${VELC_ROOT:-$here/../..}")
if [[ -n ${VELC_ENV:-} ]];then source "$VELC_ENV";else source "$root/tools/env.sh";fi
elf=$(realpath "${VELC_ELF_DIR:-$root/target/velc}")
sdk=$(realpath "${VELC_SDK_HEADERS:-$root/abi/musl/include}")
M=${MUSL_PREFIX:?Set MUSL_PREFIX}
out=${VELC_TEST_OUT:-$(mktemp -d)}
mkdir -p "$out"; out=$(realpath "$out"); cd "$out"
cc=${CC:-cc}
ar p "$elf/libvelc.a" regex.o >member.o
cmp member.o "$elf/regex.o"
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
"$cc" -std=c11 -I"$M/include" -O2 -Wall -Wextra -Werror -fno-builtin -fPIE -c "$here/spans.c" -o matrix.o
pair matrix matrix.o
test "$(wc -l <matrix-musl.txt)" = 5824
sha256sum matrix-musl.txt
"$cc" -std=c11 -I"$M/include" -O2 -Wall -Wextra -Werror -fPIE -fno-builtin -c "$here/glob.c" -o glob.o
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
python3 "$here/glob-fixture.py" "$d/tree"
ld -static -z noexecstack -o glob-musl "$M/lib/crt1.o" glob.o "$M/lib/libc.a"
ld -static -z noexecstack -o glob-velc "$elf/crt1.o" glob.o "$elf/libvelc.a"
ld -pie --dynamic-linker "$elf/libc.so" -o glob-pie "$elf/Scrt1.o" glob.o -L"$elf" -lc
for t in musl velc pie; do
    (cd "$d/tree";env -i LC_ALL=C "$out/glob-$t") >"glob-$t.txt"
done
cmp glob-musl.txt glob-velc.txt
cmp glob-musl.txt glob-pie.txt
test "$(wc -l <glob-musl.txt)" = 496
sha256sum glob-musl.txt
rm {matrix,glob}-{musl,velc,pie}.txt
echo 'Regex byte spans: 5824 guarded C.UTF-8 rows; existing shared locale glob: 496 C/C.UTF-8 private-directory rows'
