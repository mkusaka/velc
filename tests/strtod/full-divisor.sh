#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
core=$(realpath "${1:-target/velc}"); M="$MUSL_PREFIX/lib"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
for case in full-divisor full-divisor-edges full-divisor-stack; do
    cc -nostdinc -isystem abi/musl/include -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c "tests/strtod/$case.c" -o "$d/test.o"
    ld -static -z noexecstack -o "$d/musl" "$M/crt1.o" "$d/test.o" "$M/libc.a"
    ld -static -z noexecstack -o "$d/velc" "$core/crt1.o" "$d/test.o" "$core/libvelc.a"
    ld -pie -z noexecstack --dynamic-linker "$core/libc.so" -o "$d/pair" "$core/Scrt1.o" "$d/test.o" -L"$core" -lc
    [[ $(readelf -dW "$d/pair" | awk '$2=="(NEEDED)"{print $NF}') == '[libc.so]' ]]
    env -i LC_ALL=C "$d/musl" >"$d/ref"
    env -i LC_ALL=C "$d/velc" >"$d/native"
    env -i LC_ALL=C "$d/pair" >"$d/owned"
    env -i LC_ALL=C "$M/libc.so" "$d/pair" >"$d/pinned"
    for result in native owned pinned; do cmp "$d/ref" "$d/$result"; done
    if [[ $case == full-divisor-stack ]]; then
        [[ $(wc -l <"$d/ref") == 8 ]]
        echo 'Eight deeper-subnormal conversions match under read-only input guards and a protected 16 KiB stack'
    else
        [[ $(wc -l <"$d/ref") == 10753 && $(tail -n 1 "$d/ref") == rows=10752 ]]
        echo "$case: 10,752 result, end, errno and hardware exception bank records match pinned musl"
    fi
done
