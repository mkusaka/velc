#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")"
base=$(realpath "${1:?provide the release object directory}")
cc=$(realpath "${2:?provide the musl-gcc reference compiler}")
archive=$base/libvelc.a
if [[ ! -f $archive ]]; then archive=$base/libc.a; fi
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
printf '%s\n' '192.0.2.34 first-local first-alias # fixture' '2001:db8::34 v6-local # fixture' > "$tmp/hosts"
for i in $(seq 1 48); do printf '198.51.100.%s many-local # fixture\n' "$i"; done >>"$tmp/hosts"
printf 'velc-srv 401/tcp stream-alias # fixture\nvelc-srv 402/udp other-alias # fixture' > "$tmp/services"
# velc opens its tables with a private entry, so that goes to the fixture too.
wraps=(--wrap=open --wrap=__velc_open_plain --defsym=__wrap___velc_open_plain=__wrap_open --wrap=__fopen_rb_ca --wrap=malloc --wrap=calloc)
wg=(); for w in "${wraps[@]}";do wg+=("-Wl,$w"); done
"$cc" -O2 -fno-builtin -fno-pie -Wall -Wextra -Werror -c local-test.c -o "$tmp/test.o"
"$cc" -static -no-pie -Wl,-u,__fopen_rb_ca "${wg[@]}" -o "$tmp/musl" "$tmp/test.o"
ld -static -z noexecstack "${wraps[@]}" -o "$tmp/velc" "$base/crt1.o" "$tmp/test.o" "$archive"
test -z "$(nm -u "$tmp/velc")"
timeout 10 "$tmp/musl" "$tmp/hosts" "$tmp/services" >"$tmp/musl.out"
timeout 10 "$tmp/velc" "$tmp/hosts" "$tmp/services" >"$tmp/velc.out"
diff -u "$tmp/musl.out" "$tmp/velc.out"
printf 'PASS local netdb: %s same-object cases, fixture-only file opens and syscall-denied networking\n' "$(wc -l < "$tmp/velc.out")"
