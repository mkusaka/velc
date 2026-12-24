#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
b="$ROOT/tests/pwritev-fallback"; m="$MUSL_PREFIX/lib"; c=$(realpath "$1")
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
cc -nostdinc -isystem abi/musl/include -std=c11 -fno-builtin -fPIE -O2 -Wall -Wextra -Werror -Wno-missing-braces -c "$b/fixture.c" -o "$d/app.o"
ld -static -z noexecstack "$m/crt1.o" "$d/app.o" "$m/libc.a" -o "$d/ref"
ld -static -z noexecstack "$c/crt1.o" "$d/app.o" "$c/libvelc.a" -o "$d/native"
ld -pie -z noexecstack --dynamic-linker "$c/libc.so" "$c/Scrt1.o" "$d/app.o" -L"$c" -lc -o "$d/pie"
[[ $(readelf -dW "$d/pie" | awk '$2=="(NEEDED)"{print $NF}') = '[libc.so]' ]]
for elf in "$d/ref" "$d/native";do
 test -z "$(nm -u "$elf")"
 if readelf -lW "$elf" | grep 'INTERP'; then exit 30; fi
done
(cd "$VELC_REFS/musl-1.2.6"; sha256sum -c --quiet "$b/pinned-source.sha256")
for route in 0 1 2 3 4 5 6; do
 timeout 5s "$d/ref" "$route" > "$d/r"; timeout 5s "$d/native" "$route" > "$d/n"
 timeout 5s "$d/pie" "$route" > "$d/p"; timeout 5s "$m/libc.so" "$d/pie" "$route" > "$d/m"
 for mode in n p m; do cmp "$d/r" "$d/$mode"; done
 cat "$d/r"
done
sha256sum "$d/app.o"
