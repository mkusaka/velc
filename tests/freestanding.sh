#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../tools/env.sh"
cd "$ROOT"
dir=${1:-target/velc}
out="$dir/standalone"
mkdir -p "$out"
cc=${CC:-gcc}
cxx=${CXX:-g++}
"$cc" -c tests/entry.S -o "$out/entry.o"
for lang in c cxx; do
    if [[ $lang == c ]]; then
        compiler=("$cc" -std=c11)
    else
        compiler=("$cxx" -std=c++17 -x c++ -fno-rtti -fno-exceptions)
    fi
    "${compiler[@]}" -Wall -Wextra -Werror -O2 -ffreestanding -fno-builtin \
        -fno-stack-protector -fno-pie -fno-lto -nostdinc -I abi/musl/include \
        -c tests/freestanding.c -o "$out/$lang.o"
    for sym in memcpy memmove memcmp memset; do
        nm -u "$out/$lang.o" | grep -Eq "[[:space:]]U $sym$"
    done
    if ld -static -z noexecstack -o "$out/$lang-missing" "$out/entry.o" "$out/$lang.o" 2>"$out/$lang-negative.txt"; then
        echo 'invalid test: link succeeded without velc' >&2; exit 1
    fi
    for sym in memcpy memmove memcmp memset; do
        grep -q "$sym" "$out/$lang-negative.txt"
    done
    ld -static -z noexecstack -Map="$out/$lang.map" -o "$out/$lang" \
        "$out/entry.o" "$out/$lang.o" "$dir/libvelc.a"
    grep -Fq "$dir/libvelc.a(velc.o)" "$out/$lang.map"
    if readelf -lW "$out/$lang" | grep -q 'INTERP'; then exit 1; fi
    test -z "$(nm -u "$out/$lang")"
    for sym in memcpy memmove memcmp memset; do
        nm --defined-only "$out/$lang" | grep -Eq "[[:space:]]T $sym$"
    done
    "$out/$lang"
    printf 'PASS %s: static no-libc ELF, exact symbol binding + missing-archive control\n' "$lang"
done

