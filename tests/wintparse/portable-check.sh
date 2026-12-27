#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
r=$(realpath "${VELC_ROOT:-$here/../..}")
if [[ -n ${VELC_ENV:-} ]]; then source "$VELC_ENV"; else source "$r/tools/env.sh"; fi
elf=$(realpath "${VELC_ELF_DIR:-$r/target/velc}")
wide=$(realpath "${VELC_WIDE_SOURCE:-$r/crates/velc-wintparse/src}")
narrow=$(realpath "${VELC_NARROW_SOURCE:-$r/crates/velc-intparse/src}")
sdk=$(realpath "${VELC_SDK_HEADERS:-$r/abi/musl/include}")
cc=${MUSL_PREFIX:?Set MUSL_PREFIX}/bin/musl-gcc
tests=${LIBC_TEST_ROOT:-${VELC_REFS:-$r/.refs}/libc-test}/src
v=$(dirname "$(realpath "$(command -v verus)")")
out=${VELC_TEST_OUT:-$(mktemp -d)}
mkdir -p "$out"; cd "$out"
for tuple in "wintparse:$wide" "intparse:$narrow"; do
    name=${tuple%%:*}; src=${tuple#*:}
    flags=(--crate-name "velc_$name" --edition 2024 --crate-type lib -Copt-level=3 -Cpanic=abort -Crelocation-model=pic -Ccodegen-units=1 -Cmetadata=velc --emit=obj "$src/standalone.rs")
    verus --output-json --compile "${flags[@]}" -o "$name.o" >"$name.json"
    rustc "${flags[@]}" --extern "vstd=$v/libvstd.rlib" -L"dependency=$v" -o "$name-rustc.o"
    cmp "$name.o" "$name-rustc.o"
    clippy-driver "${flags[@]}" --extern "vstd=$v/libvstd.rlib" -L"dependency=$v" -o "$name-clippy.o" -D warnings
    if [[ $name == intparse || ${VELC_WIDE_IN_ARCHIVE:-1} == 1 ]]; then
        cp "$elf/$name.o" "$name-archive.o"
        cmp "$name.o" "$name-archive.o"
    fi
    if [[ ${VELC_WIDE_IN_ARCHIVE:-1} == 1 ]]; then
        python3 "$r/verification/static.py" "$name" "$name.json"
    fi
done
python3 "$here/abi.py" "${MUSL_PREFIX}/lib/libc.a" wintparse.o
objs=(wintparse.o)
if [[ ${VELC_WIDE_IN_ARCHIVE:-1} == 1 ]]; then objs=(); fi
"$cc" -O2 -fno-pie -ffreestanding -fno-builtin -Wall -Wextra -Werror -c "$here/differential.c" -o delta.o
"$cc" -static delta.o -o musl
ld -static -z noexecstack -Map=velc.map -o velc "$elf/crt1.o" delta.o "${objs[@]}" "$elf/libvelc.a"
test -z "$(nm -u velc)"
test -z "$(readelf -lW velc |grep -E 'INTERP|DYNAMIC' || :)"
./musl >musl.bin
./velc >velc.bin
python3 "$here/compare.py"

test "$(git -C "$tests/.." rev-parse HEAD)" = 18e28496adee3d84fefdda6efcb9c5b8996a2398
git -C "$tests/.." diff --quiet HEAD -- src/functional/wcstol.c src/common
"$cc" -c -I"$tests/common" "$tests/functional/wcstol.c" -o upstream-test.o
"$cc" -c -I"$tests/common" "$tests/common/print.c" -o upstream-print.o
ld -static -z noexecstack -o upstream "$elf/crt1.o" upstream-test.o upstream-print.o "${objs[@]}" "$elf/libvelc.a"
./upstream

gccinclude=$(cc -print-file-name=include)
cc -std=c11 -ffreestanding -fno-builtin -fno-pie -nostdinc -isystem "$sdk" -isystem "$gccinclude" -Wall -Wextra -Werror -c "$here/sdk.c" -o sdk.o
c++ -x c++ -std=c++17 -ffreestanding -fno-builtin -nostdinc -isystem "$sdk" -isystem "$gccinclude" -Wall -Wextra -Werror -fsyntax-only "$here/sdk.c"
ld -static -z noexecstack -o sdk "$elf/crt1.o" sdk.o "${objs[@]}" "$elf/libvelc.a"
./sdk
echo 'native pinned upstream wcstol and staged SDK C/C++ declarations passed'
