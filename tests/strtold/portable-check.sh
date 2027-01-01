#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
root=$(realpath "${VELC_ROOT:-$here/../..}")
if [[ -n ${VELC_ENV:-} ]]; then source "$VELC_ENV"; else source "$root/tools/env.sh"; fi
input=$(realpath "${VELC_FP_SOURCE:-$root/crates/velc-strtod/src}")
elf=$(realpath "${VELC_ELF_DIR:-$root/target/velc}")
musl=${MUSL_PREFIX:?Set MUSL_PREFIX}
tests=${LIBC_TEST_ROOT:-${VELC_REFS:-$root/.refs}/libc-test}/src
sdk=$(realpath "${VELC_SDK_HEADERS:-$root/abi/musl/include}")
v=$VERUS_DIR
cc=$musl/bin/musl-gcc
out=${VELC_TEST_OUT:-$(mktemp -d)}
mkdir -p "$out";cd "$out"
flags=(--crate-name velc_strtod --edition 2024 --crate-type lib -Copt-level=3 -Cpanic=abort -Crelocation-model=pic -Ccodegen-units=1 -Cmetadata=velc --emit=obj "$input/standalone.rs")
for name in musl ieee; do
    cfg=()
    if [[ $name == ieee ]]; then cfg+=(--cfg velc_fp_exact_ieee); fi
    verus --no-cheating --output-json --compile "${cfg[@]}" "${flags[@]}" -o "$name.o" >"$name.json"
    velc-with rustc "${cfg[@]}" "${flags[@]}" --extern "vstd=$v/libvstd.rlib" -L"dependency=$v" -o "$name-rustc.o"
    cmp "$name.o" "$name-rustc.o"
    velc-with clippy-driver "${cfg[@]}" "${flags[@]}" --extern "vstd=$v/libvstd.rlib" -L"dependency=$v" -o "$name-clippy.o" -Dwarnings
done
objs=(musl.o)
if [[ ${VELC_FP_IN_ARCHIVE:-1} == 1 ]]; then
    cp "$elf/strtod.o" archive.o
    cmp musl.o archive.o
    python3 "$root/verification/static.py" strtod musl.json
    objs=()
fi
python3 "$here/abi80.py" "$musl/lib/libc.a" musl.o
"$cc" -O2 -ffreestanding -fno-builtin -Wall -Wextra -Werror -fno-pie -c "$here/differential.c" -o differential.o
"$cc" -static differential.o -o reference
ld -static -z noexecstack -Map=compat.map -o compatible "$elf/crt1.o" differential.o "${objs[@]}" "$elf/libvelc.a"
ld -static -z noexecstack -Map=ieee.map -o mathematical "$elf/crt1.o" differential.o ieee.o "$elf/libvelc.a"
for f in reference compatible mathematical; do
    test -z "$(nm -u "$f")"
    test -z "$(readelf -lW "$f"|grep -E 'INTERP|DYNAMIC' || :)"
done
python3 "$here/corpus.py"
./reference <corpus.txt >ref.bin
./compatible <corpus.txt >compat.bin
./mathematical <corpus.txt >ieee.bin
python3 "$here/compare.py" --strict
"$cc" -O2 -fno-builtin -Wall -Wextra -Werror -c "$here/x87-traps.c" -o x87-traps.o
"$cc" -static x87-traps.o -o x87-traps-ref
ld -static -z noexecstack -o x87-traps "$elf/crt1.o" x87-traps.o "${objs[@]}" "$elf/libvelc.a"
./x87-traps-ref
./x87-traps
"$cc" -O2 -fno-builtin -Wall -Wextra -Werror -c "$here/ring-witness.c" -o ring-witness.o
"$cc" -static ring-witness.o -o ring-witness-ref
ld -static -z noexecstack -o ring-witness "$elf/crt1.o" ring-witness.o "${objs[@]}" "$elf/libvelc.a"
./ring-witness-ref musl <ring-witness.txt
./ring-witness velc <ring-witness.txt
test "$(git -C "$tests/.." rev-parse HEAD)" = 18e28496adee3d84fefdda6efcb9c5b8996a2398
git -C "$tests/.." diff --quiet HEAD -- src/functional/strtold.c src/functional/sscanf_long.c src/common
"$cc" -O2 -c -I"$tests/common" "$tests/common/print.c" -o upstream-print.o
"$cc" -O2 -c -I"$tests/common" "$tests/common/setrlim.c" -o upstream-rlim.o
for name in strtold sscanf_long; do
    "$cc" -O2 -c -I"$tests/common" "$tests/functional/$name.c" -o upstream-test.o
    ld -static -z noexecstack -o "$name" "$elf/crt1.o" upstream-test.o upstream-{print,rlim}.o "${objs[@]}" "$elf/libvelc.a"
    "./$name"
done
hostinclude=$(cc -print-file-name=include)
cc -std=c11 -ffreestanding -fno-builtin -fno-pie -nostdinc -isystem "$sdk" -isystem "$hostinclude" -Wall -Wextra -Werror -c "$here/sdk.c" -o sdk.o
c++ -x c++ -std=c++17 -ffreestanding -fno-builtin -nostdinc -isystem "$sdk" -isystem "$hostinclude" -Wall -Wextra -Werror -fsyntax-only "$here/sdk.c"
ld -static -z noexecstack -o sdk "$elf/crt1.o" sdk.o "${objs[@]}" "$elf/libvelc.a"
./sdk
"$cc" -O2 -fno-builtin -ffreestanding -c "$here/minstack.c" -o minstack.o
ld -static -z noexecstack -Map=minstack.map -o minstack "$elf/crt1.o" minstack.o "${objs[@]}" "$elf/libvelc.a"
./minstack
ld -static -z noexecstack -o minstack-ieee "$elf/crt1.o" minstack.o ieee.o "$elf/libvelc.a"
./minstack-ieee
echo 'pinned upstream and 16 KiB native pthread binary80 cases passed'
if [[ ${VELC_FP_IN_ARCHIVE:-1} == 1 ]]; then
    # The independent private interpreter must own the newly exported
    # symbols; canonical libc.so DT_NEEDED is the only dependency.
    python3 "$here/abi80.py" "$musl/lib/libc.so" "$elf/libc.so"
    cc -std=c11 -fPIE -ffreestanding -fno-builtin -nostdinc -isystem "$sdk" -isystem "$hostinclude" -Wall -Wextra -Werror -c "$here/sdk.c" -o sdk-dynamic.o
    ld -pie --dynamic-linker "$elf/libc.so" -Map=sdk-dynamic.map -o sdk-dynamic "$elf/Scrt1.o" sdk-dynamic.o -L"$elf" -lc
    readelf -lW sdk-dynamic | grep -F "Requesting program interpreter: $elf/libc.so]" >/dev/null
    test "$(readelf -dW sdk-dynamic | grep -c NEEDED)" = 1
    readelf -dW sdk-dynamic | grep -F 'Shared library: [libc.so]' >/dev/null
    env -i "$PWD/sdk-dynamic"
    echo 'private-interpreter SDK binary80 smoke passed'
fi
