#!/usr/bin/env bash
set -euo pipefail
C=$(realpath "${1:?core dir}"); M=$(realpath "${2:?musl lib dir}")
cd "$(dirname "$0")/../.."
W=$(mktemp -d); trap 'rm -rf -- "$W"' EXIT
printf '192.0.2.10 v4-owned ignored\n2001:db8::21 v6-owned ignored\n' >"$W/hosts"
chmod 0444 "$W/hosts"
before=$(sha256sum "$W/hosts")
cc -nostdinc -isystem abi/musl/include -std=c11 -fno-builtin -fno-pie -O2 -Wall -Wextra -Werror \
    -c tests/s93r-reverse-hostent/fixture.c -o "$W/check.o"
wrap=(--wrap=__velc_open_plain --wrap=__fopen_rb_ca --wrap=__res_send)
ld -static -z noexecstack "${wrap[@]}" -u __fopen_rb_ca -o "$W/ref" "$M/crt1.o" "$W/check.o" "$M/libc.a"
ld -static -z noexecstack "${wrap[@]}" -u __velc_open_plain -o "$W/velc" "$C/crt1.o" "$W/check.o" "$C/libvelc.a"
for t in ref velc; do
    env -i LC_ALL=C timeout 10 "$W/$t" "$W/hosts" >"$W/$t.out" 2>"$W/$t.err"
    test ! -s "$W/$t.err"; test "$(wc -l <"$W/$t.out")" = 96
done
test "$before" = "$(sha256sum "$W/hosts")"
cmp "$W/ref.out" "$W/velc.out"
sha256sum "$W/ref.out"
