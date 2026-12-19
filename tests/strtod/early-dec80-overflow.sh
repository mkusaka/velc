#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
core=$(realpath "${1:-target/velc}"); M="$MUSL_PREFIX/lib"; before=${2:-}
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cc -nostdinc -isystem abi/musl/include -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c tests/strtod/early-dec80-overflow.c -o "$d/matrix.o"
ld -static -z noexecstack -o "$d/musl" "$M/crt1.o" "$d/matrix.o" "$M/libc.a"
ld -static -z noexecstack -o "$d/velc" "$core/crt1.o" "$d/matrix.o" "$core/libvelc.a"
ld -pie -z noexecstack --dynamic-linker "$core/libc.so" -o "$d/pair" "$core/Scrt1.o" "$d/matrix.o" -L"$core" -lc
[[ $(readelf -dW "$d/pair" | awk '$2=="(NEEDED)"{print $NF}') == '[libc.so]' ]]
if [[ -n "$before" ]]; then
    ld -static -z noexecstack -o "$d/before" "$before/crt1.o" "$d/matrix.o" "$before/libvelc.a"
fi
for seed in 1160171353 3981664289; do
    env -i LC_ALL=C "$d/musl" "$seed" >"$d/ref"
    env -i LC_ALL=C "$d/velc" "$seed" >"$d/native"
    env -i LC_ALL=C "$d/pair" "$seed" >"$d/owned"
    env -i LC_ALL=C "$M/libc.so" "$d/pair" "$seed" >"$d/pinned"
    args=("$d/ref" "$d/native" "$d/owned" "$d/pinned")
    if [[ -n "$before" ]]; then
        env -i LC_ALL=C "$d/before" "$seed" >"$d/prior"
        args+=("$d/prior")
    fi
    python3 tests/strtod/early-dec80-overflow.py "${args[@]}"
done
