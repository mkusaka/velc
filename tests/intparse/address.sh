#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
core=$(realpath "${1:-target/velc}"); M="$MUSL_PREFIX/lib"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cc -nostdinc -isystem abi/musl/include -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c tests/intparse/address.c -o "$d/check.o"
ld -static -z noexecstack -o "$d/reference" "$M/crt1.o" "$d/check.o" "$M/libc.a"
ld -static -z noexecstack -o "$d/candidate" "$core/crt1.o" "$d/check.o" "$core/libvelc.a"
ld -pie -z noexecstack --dynamic-linker "$core/libc.so" -o "$d/pair" "$core/Scrt1.o" "$d/check.o" -L"$core" -lc
[[ $(readelf -dW "$d/pair"|awk '$2=="(NEEDED)"{print $NF}') == '[libc.so]' ]]
python3 tests/intparse/address.py "$M/libc.so" "$core/libc.so" "$d/reference" "$d/candidate" "${@:2}"
env -i LC_ALL=C "$d/reference"
env -i LC_ALL=C "$d/candidate"
env -i LC_ALL=C "$d/pair"
env -i LC_ALL=C "$M/libc.so" "$d/pair"
echo 'Function pointer identity agrees in two native static ELFs and the same PIE'
