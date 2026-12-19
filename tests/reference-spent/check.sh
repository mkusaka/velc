#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
core=$(realpath "$1"); m="$MUSL_PREFIX/lib"; d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
(cd "$VELC_REFS/musl-1.2.6"; sha256sum -c --quiet "$ROOT/tests/reference-spent/pinned-source.sha256")
cc -nostdinc -isystem abi/musl/include -std=c11 -fPIE -O2 -Wall -Wextra -Werror -c tests/reference-spent/fixture.c -o "$d/app.o"
ld -static -z noexecstack "$m/crt1.o" "$d/app.o" "$m/libc.a" -o "$d/ref"
ld -static -z noexecstack "$core/crt1.o" "$d/app.o" "$core/libvelc.a" -o "$d/native"
ld -pie -z noexecstack --dynamic-linker "$core/libc.so" "$core/Scrt1.o" "$d/app.o" -L"$core" -lc -o "$d/pie"
[[ $(readelf -dW "$d/pie"|awk '$2=="(NEEDED)"{print $NF}') = '[libc.so]' ]]
python3 "$ROOT/tests/reference-spent/elf.py" "$m/libc.so" "$core/libc.so" "$d/ref" "$d/native"
timeout 5s "$d/ref" >"$d/r"; timeout 5s "$d/native" >"$d/n"; timeout 5s "$d/pie" >"$d/p"; timeout 5s "$m/libc.so" "$d/pie" >"$d/m"
for a in n p m; do cmp "$d/r" "$d/$a";done; cat "$d/r"
