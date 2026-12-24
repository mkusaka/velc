#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
c=$(realpath "${1:-target/velc}");m=$MUSL_PREFIX/bin/musl-gcc;t=$(mktemp -d);trap 'rm -rf -- "$t"' EXIT
cc -nostdinc -isystem abi/musl/include -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIE -c tests/hex-tiny/matrix.c -o "$t/f.o"
"$m" -static -no-pie "$t/f.o" -o "$t/ref"
ld -static -z noexecstack -o "$t/native" "$c/crt1.o" "$t/f.o" "$c/libvelc.a"
"$m" -pie "-Wl,--dynamic-linker,$t/loader" "$t/f.o" -o "$t/pie"
test "$(readelf -dW "$t/pie"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p')" = libc.so
sha=$(sha256sum "$t/pie")
for k in ref native pinned-owned owned;do
 case "$k" in ref|native)b="$t/$k";;pinned-owned)b="$t/pie";ln -sfn "$MUSL_SO" "$t/loader";;owned)b="$t/pie";ln -sfn "$c/libc.so" "$t/loader";;esac
 env -i LC_ALL=C "$b" >"$t/$k.out";cmp "$t/ref.out" "$t/$k.out"
done
test "$(sha256sum "$t/pie")" = "$sha"
rows=$(wc -l <"$t/ref.out");test "$rows" = 4080
test "$(sha256sum "$t/ref.out"|cut -d' ' -f1)" = 67a114b69988858f0e8291d2fea7c8ca260500fe9a2696ce8d03b6686d070330
echo 'PASS hex tiny precision: 4080 exact byte, wide and wide-memory stream outputs with errno and fenv, two static and same PIE'
