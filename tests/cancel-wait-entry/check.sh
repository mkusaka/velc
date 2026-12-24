#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
stage=$(realpath "${1:-$ROOT/target/velc}")
src="$ROOT/tests/cancel-wait-entry"; transport="$ROOT/tests/cancel-public/transport.c"
sdk="$ROOT/tools/velc-cc"; export VELC_OUT="$stage"
tmp=$(mktemp -d); trap 'rm -rf -- "$tmp"' EXIT; cd "$tmp"
opts=(-std=c11 -Wall -Wextra -Werror -O2)
bash "$sdk" --velc-dynamic "${opts[@]}" -c "$src/fixture.c" -o cases.o
bash "$sdk" --velc-dynamic "${opts[@]}" -DVELC_PRIVATE -c "$transport" -o private.o
bash "$sdk" --velc-dynamic "${opts[@]}" -c "$transport" -o neutral.o
"$MUSL_PREFIX/bin/musl-gcc" "${opts[@]}" -DMUSL_REFERENCE -c "$transport" -o reference.o
"$MUSL_PREFIX/bin/musl-gcc" -static -no-pie cases.o reference.o -o ref
bash "$sdk" -Wl,-Map=own.map cases.o private.o -o own
bash "$sdk" -static-pie cases.o private.o -o pie
bash "$sdk" --velc-dynamic cases.o neutral.o -o dyn
for o in wait sem thread; do grep -F "libvelc.a($o.o)" own.map >/dev/null; done
test -z "$(nm -u own)" && test -z "$(nm -u pie)"
readelf -lW dyn | grep -F "Requesting program interpreter: $stage/libc.so]" >/dev/null
run() { timeout --kill-after=1s 20s env -i LC_ALL=C "$@"; }
for k in ref own pie; do run "./$k" >"$k.out"; done
cmp ref.out own.out; cmp ref.out pie.out
run ./ref no-request >base.out
run ./dyn no-request >dyn.out
run "$MUSL_PREFIX/lib/libc.so" ./dyn no-request >ref-dso.out
cmp base.out dyn.out; cmp dyn.out ref-dso.out
test "$(wc -l <own.out)" = 100
test "$(wc -l <dyn.out)" = 28
bash "$sdk" --velc-dynamic "${opts[@]}" -c "$src/binding.c" -o binding.o
"$MUSL_PREFIX/bin/musl-gcc" -static -no-pie -Wl,--wrap=pthread_testcancel binding.o -o binding-ref
bash "$sdk" -Wl,--wrap=pthread_testcancel binding.o -o binding-own
bash "$sdk" -static-pie -Wl,--wrap=pthread_testcancel binding.o -o binding-pie
for k in ref own pie; do run "./binding-$k" >"binding-$k.out"; done
cmp binding-ref.out binding-own.out; cmp binding-ref.out binding-pie.out
cat own.out
echo "PASS fixed musl vs static and static PIE entry only; 100 full and 28 request-free dynamic cases"
