#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
native=$1; pin=$2
cc -std=c11 -O3 -fPIE -fno-builtin -Wall -Wextra -Werror -c bench.c -o bench.o
ld -static -z noexecstack -o native "$native/crt1.o" bench.o "$native/libvelc.a"
ld -static -z noexecstack -o musl "$pin/lib/crt1.o" bench.o "$pin/lib/libc.a"
cc -static -Wl,-z,noexecstack -o glibc bench.o -lm
for exe in native musl glibc; do
 test -z "$(nm -u "$exe")"; ! readelf -lW "$exe"|grep -Eq 'INTERP|DYNAMIC'
 for s in erfl erfcl; do nm --defined-only "$exe"|grep -E " [TW] $s\$" >/dev/null; done
done
sha256sum bench.c bench.o native musl glibc
printf '%s  %s\n' "$(sha256sum "$native/libvelc.a"|cut -d' ' -f1)" native-archive "$(sha256sum "$pin/lib/libc.a"|cut -d' ' -f1)" musl-archive
