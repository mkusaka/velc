#!/usr/bin/env bash
set -euo pipefail
cd -- "$(dirname -- "${BASH_SOURCE[0]}")"
old=$1; new=$2; refs=$3
cc -std=c11 -O3 -fPIE -fno-builtin -Wall -Wextra -Werror -c bench.c -o bench.o
ld -static -z noexecstack -o baseline "$old/crt1.o" bench.o "$old/libvelc.a"
ld -static -z noexecstack -o optimized "$new/crt1.o" bench.o "$new/libvelc.a"
ld -static -z noexecstack -o musl "$refs/lib/crt1.o" bench.o "$refs/lib/libc.a"
cc -static -Wl,-z,noexecstack -o glibc bench.o -lm
for f in baseline optimized musl glibc; do
  [[ -z $(nm -u "$f") ]]
  ! readelf -lW "$f"|grep -Eq 'INTERP|DYNAMIC'
done
receipt() { printf '%s  %s
' "$(sha256sum "$1" | cut -d ' ' -f 1)" "$2"; }
receipt bench.c benchmark-source
receipt bench.o shared-C-object
receipt baseline old-a649-executable
receipt optimized optimized-v2-executable
receipt musl pinned-musl-executable
receipt glibc glibc-2.41-executable
receipt "$old/libvelc.a" old-a649-archive
receipt "$new/libvelc.a" optimized-v2-archive
receipt "$refs/lib/libc.a" pinned-musl-archive
