#!/usr/bin/env bash
# One controlled ELF linked against the reference once, alternately booted
# with each isolated PT_INTERP target. No host search path or system install.
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
core=$(realpath "${1:-target/velc}")
out="target/tests/$(basename "$core")-loader"
mkdir -p "$out"
work=$(mktemp -d "$(realpath "$out")/private-XXXXXXXX")
trap 'rm -rf -- "$work"' EXIT
ccopts=(-std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -ftls-model=initial-exec -fstack-protector-all)
ldopts=(-pie --hash-style=both -z nocopyreloc -z now -z text -z relro -z noexecstack)
for name in smoke info noplt; do
    src=$name
    opts=()
    start="$MUSL_PREFIX/lib/Scrt1.o"
    if [[ $name == noplt ]]; then src=smoke; opts=(-fno-plt); start="$core/Scrt1.o"; fi
    "$MUSL_PREFIX/bin/musl-gcc" "${ccopts[@]}" "${opts[@]}" -c "tests/loader/$src.c" -o "$work/$name.o"
    # This one ELF must run under both providers, without a relink.
    ld "${ldopts[@]}" -o "$work/$name" --dynamic-linker "$work/chosen" \
       "$start" "$work/$name.o" -L"$MUSL_PREFIX/lib" -l:libc.so
done
# Ordinary GNU-hash-only, lazy-PLT-requesting inputs, including actual
# R_X86_64_COPY data from GCC's default executable code model. Both
# providers receive exactly the same executable bytes.
for name in pic plain copy; do
    src=smoke
    opts=(-fPIE)
    if [[ $name == pic ]]; then opts=(-fPIC); fi
    if [[ $name == copy ]]; then src=copy; fi
    "$MUSL_PREFIX/bin/musl-gcc" "${ccopts[@]}" "${opts[@]}" -pie \
        -Wl,--hash-style=gnu,-z,lazy,-z,relro,-z,noexecstack,--dynamic-linker,"$work/chosen" \
        "tests/loader/$src.c" -o "$work/$name"
done
# A candidate-only application link using no reference CRT or library.
ld "${ldopts[@]}" -o "$work/native" --dynamic-linker "$core/libc.so" \
    "$core/Scrt1.o" "$work/smoke.o" -L"$core" -l:libc.so
"$MUSL_PREFIX/bin/musl-gcc" "${ccopts[@]}" -fPIE -c tests/loader/copy.c -o "$work/copy.o"
ld -pie --hash-style=gnu -z now -z text -z relro -z noexecstack -o "$work/native-copy" \
    --dynamic-linker "$core/libc.so" "$core/Scrt1.o" "$work/copy.o" -L"$core" -l:libc.so
if ld "${ldopts[@]}" -o "$work/missing" --dynamic-linker "$core/libc.so" \
    "$core/Scrt1.o" "$work/smoke.o" >"$work/missing.log" 2>&1; then exit 1; fi
grep -q 'undefined reference.*__libc_start_main' "$work/missing.log"
VELC_OUT="$core" tools/velc-cc --velc-dynamic -O2 -Wall -Wextra -Werror tests/loader/smoke.c -o "$work/sdk"
VELC_OUT="$core" tools/velc-cc --velc-dynamic -O2 -Wall -Wextra -Werror -c tests/loader/smoke.c -o "$work/sdk.o"
VELC_OUT="$core" tools/velc-cc --velc-dynamic "$work/sdk.o" -o "$work/split"
source tests/loader/modules.sh
python3 tests/loader/run.py "$work" "$core" "$MUSL_SO" "$out/report.json"
