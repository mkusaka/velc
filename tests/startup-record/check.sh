#!/usr/bin/env bash
set -euo pipefail
core=$(realpath "${1:?Velc library directory}")
musl=$(realpath "${2:?musl prefix}")
here=$(cd "$(dirname "$0")" && pwd)
t=$(mktemp -d); trap 'rm -rf "$t"' EXIT
archive="$core/libc.a"
if [[ $(uname -m) == x86_64 ]]; then archive="$core/libvelc.a"; fi
for bytes in 0 32 4096; do
    flags=()
    if ((bytes)); then flags+=("-DTLS_BYTES=$bytes"); fi
    gcc -std=c11 -O2 -Wall -Wextra -Werror -fPIE -nostdinc -isystem "$musl/include" \
        "${flags[@]}" -c "$here/lifetime.c" -o "$t/lifetime.o"
    "$musl/bin/musl-gcc" -static -no-pie "$t/lifetime.o" -o "$t/ref"
    gcc -nostdlib -static -no-pie "$core/crt1.o" "$t/lifetime.o" \
        -Wl,--start-group "$archive" -lgcc -Wl,--end-group -o "$t/owned"
    gcc -nostdlib -static-pie -Wl,-z,now,-z,relro,-z,text "$core/rcrt1.o" "$t/lifetime.o" \
        -Wl,--start-group "$archive" -lgcc -Wl,--end-group -o "$t/pie"
    for exe in owned pie; do
        objdump -tC "$t/$exe" | awk '/BUILTIN_TLS/ {print; if ($4==".bss") found=1} END {exit !found}' || {
            echo "$exe: missing built-in TLS in .bss" >&2
            exit 1
        }
    done
    for mode in exit join detach-before detach-after fork; do
        for exe in ref owned pie; do timeout -k 2 12 "$t/$exe" "$mode"; done
    done
done
printf 'PASS: initial record is in BSS and survives join, detach, fork and exit\n'
