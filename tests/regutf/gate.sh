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
cp "$elf/regex.o" member.o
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
"$cc" -std=c11 -I"$M/include" -O2 -Wall -Wextra -Werror -fno-builtin -fPIE -c "$here/matrix.c" -o matrix.o
pair matrix matrix.o
test "$(wc -l <matrix-musl.txt)" = 38912
sha256sum matrix-musl.txt
rm matrix-{musl,velc,pie}.txt
python3 "$here/abi.py" "$M/lib/libc.a" "$elf/libvelc.a" "$M/lib/libc.so" "$elf/libc.so"
"$cc" -std=c11 -I"$sdk" -Wall -Wextra -Werror -fno-builtin -fPIE -c "$here/guard.c" -o guard.o
ld -static -z noexecstack -o guard-velc "$elf/crt1.o" guard.o "$elf/libvelc.a"
ld -pie --dynamic-linker "$elf/libc.so" -o guard-pie "$elf/Scrt1.o" guard.o -L"$elf" -lc
env -i LC_ALL=C ./guard-velc
env -i LC_ALL=C ./guard-velc wide
env -i LC_ALL=C ./guard-pie
env -i LC_ALL=C ./guard-pie wide
suite=${LIBC_TEST_ROOT:-${VELC_REFS:-$root/.refs}/libc-test}
test "$(git -C "$suite" rev-parse HEAD)" = 18e28496adee3d84fefdda6efcb9c5b8996a2398
git -C "$suite" diff --quiet HEAD --
"$cc" -I"$M/include" -I"$suite/src/common" -O2 -fPIE -c "$suite/src/common/print.c" -o print.o
for t in regex-backref-0 regex-bracket-icase regex-ere-backref regex-escaped-high-byte regex-negated-range regexec-nosub; do
  "$cc" -I"$M/include" -I"$suite/src/common" -O2 -fPIE -c "$suite/src/regression/$t.c" -o "$t.o"
  pair "$t" "$t.o" print.o
done
"$cc" -I"$M/include" -fno-builtin -O2 -fPIE -c "$root/tests/regex_cross/smoke.c" -o cross.o
pair cross cross.o
test "$(wc -l <cross-musl.txt)" = 1512
rm cross-{musl,velc,pie}.txt
echo 'UTF-8 regex: 38,912 guarded valid cases, plus unchanged ASCII and upstream fixtures'
