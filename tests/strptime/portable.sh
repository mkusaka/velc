#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(realpath "${VELC_ROOT:-$here/../..}")
if [[ -n ${VELC_ENV:-} ]];then source "$VELC_ENV";else source "$root/tools/env.sh";fi
elf=$(realpath "${VELC_ELF_DIR:-$root/target/velc}")
src=$(realpath "${VELC_STRPTIME_SOURCE:-$root/crates/velc-strptime/src}")
musl=${MUSL_PREFIX:?Set MUSL_PREFIX}
suite=${LIBC_TEST_ROOT:-${VELC_REFS:-$root/.refs}/libc-test}
sdk=$(realpath "${VELC_SDK_HEADERS:-$root/abi/musl/include}")
cc=$musl/bin/musl-gcc
v=$(dirname "$(realpath "$(command -v verus)")")
out=${VELC_TEST_OUT:-$(mktemp -d)}
mkdir -p "$out";cd "$out"
f=(--edition 2024 --crate-name velc_strptime --crate-type lib -Copt-level=3 -Cpanic=abort -Crelocation-model=pic -Ccodegen-units=1 -Cmetadata=velc --emit=obj "$src/standalone.rs")
verus --no-cheating --output-json --compile "${f[@]}" -o strptime.o >strptime.json
rustc "${f[@]}" --extern "vstd=$v/libvstd.rlib" -L"dependency=$v" -o normal.o
cmp strptime.o normal.o
clippy-driver "${f[@]}" --extern "vstd=$v/libvstd.rlib" -L"dependency=$v" -o lint.o -D warnings
obj=(strptime.o)
if [[ ${VELC_STRPTIME_IN_ARCHIVE:-1} == 1 ]];then
    cp "$elf/strptime.o" archive.o
    cmp archive.o strptime.o
    python3 "$root/verification/static.py" strptime strptime.json
    obj=()
fi
python3 "$here/abi.py" "$musl/lib/libc.a" strptime.o
"$cc" -O2 -Wall -Wextra -Werror -fno-builtin -ffreestanding -fno-pie -c "$here/differential.c" -o delta.o
"$cc" -static delta.o -o musl
ld -static -z noexecstack -Map=velc.map -o velc "$elf/crt1.o" delta.o "${obj[@]}" "$elf/libvelc.a"
test -z "$(nm -u velc)"
test -z "$(readelf -lW velc |grep -E 'INTERP|DYNAMIC' || :)"
env -i TZ=UTC0 LC_ALL=C ./musl >musl.bin
env -i TZ=UTC0 LC_ALL=C ./velc >velc.bin
python3 "$here/compare.py"
[[ $(git -C "$suite" rev-parse HEAD) = 18e28496adee3d84fefdda6efcb9c5b8996a2398 ]]
for x in src/functional/strptime.c src/common/print.c; do
  "$cc" -O2 -I"$suite/src/common" -c "$suite/$x" -o "$(basename "$x").o"
done
"$cc" -static strptime.c.o print.c.o -o musl-upstream
ld -static -z noexecstack -Map=velc-upstream.map -o velc-upstream "$elf/crt1.o" strptime.c.o print.c.o "${obj[@]}" "$elf/libvelc.a"
for p in musl-upstream velc-upstream; do
    rc=0; env -i TZ=UTC0 LC_ALL=C "./$p" >"$p.stdout" 2>"$p.stderr" || rc=$?
    test "$rc" = 1
done
cmp musl-upstream.stdout velc-upstream.stdout
cmp musl-upstream.stderr velc-upstream.stderr
test "$(wc -l <musl-upstream.stdout)" -eq 2
grep -F '%s' musl-upstream.stdout
grep -F '%z' musl-upstream.stdout
echo "upstream oracle: two identical pinned diagnoses, not two passing upstream executions"
hostinclude=$(cc -print-file-name=include)
cc -std=c11 -ffreestanding -fno-builtin -fno-pie -nostdinc -isystem "$sdk" -isystem "$hostinclude" -Wall -Wextra -Werror -c "$here/sdk.c" -o sdk.o
c++ -x c++ -std=c++17 -ffreestanding -fno-builtin -nostdinc -isystem "$sdk" -isystem "$hostinclude" -Wall -Wextra -Werror -fsyntax-only "$here/sdk.c"
ld -static -z noexecstack -o sdk "$elf/crt1.o" sdk.o "${obj[@]}" "$elf/libvelc.a"
env -i TZ=UTC0 LC_ALL=C ./sdk
if [[ ${VELC_STRPTIME_IN_ARCHIVE:-1} == 1 ]];then
    python3 "$here/abi.py" "$musl/lib/libc.so" "$elf/libc.so"
    cc -std=c11 -fPIE -ffreestanding -fno-builtin -nostdinc -isystem "$sdk" -isystem "$hostinclude" -Wall -Wextra -Werror -c "$here/sdk.c" -o sdk-pie.o
    ld -pie --dynamic-linker "$elf/libc.so" -Map=sdk-pie.map -o sdk-pie "$elf/Scrt1.o" sdk-pie.o -L"$elf" -lc
    readelf -lW sdk-pie | grep -F "Requesting program interpreter: $elf/libc.so]" >/dev/null
    test "$(readelf -dW sdk-pie | grep -c NEEDED)" = 1
    readelf -dW sdk-pie |grep -F 'Shared library: [libc.so]' >/dev/null
    env -i LC_ALL=C TZ=UTC0 "$PWD/sdk-pie"
fi
echo 'native strptime header and owned static/interpreter SDK smoke passed'
