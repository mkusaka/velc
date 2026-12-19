#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
core=$(realpath "${1:-$ROOT/target/velc}")
here=$ROOT/tests/cancel-join
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
export VELC_OUT="$core"
sdk="$ROOT/tools/velc-cc"
cd "$out"
opts=(-std=c11 -Wall -Wextra -Werror -O2)
bash "$sdk" --velc-dynamic "${opts[@]}" -c "$here/fixture.c" -o pair.o
transport="$ROOT/tests/cancel-public/transport.c"
bash "$sdk" --velc-dynamic "${opts[@]}" -DVELC_PRIVATE -c "$transport" -o private.o
bash "$sdk" --velc-dynamic "${opts[@]}" -c "$transport" -o neutral.o
"$MUSL_PREFIX/bin/musl-gcc" "${opts[@]}" -DMUSL_REFERENCE -c "$transport" -o reference.o
"$MUSL_PREFIX/bin/musl-gcc" -static -no-pie pair.o reference.o -o ref
bash "$sdk" -Wl,-Map=own.map pair.o private.o -o own
bash "$sdk" -static-pie pair.o private.o -o pie
bash "$sdk" --velc-dynamic pair.o neutral.o -o dyn
grep -F 'libvelc.a(thread.o)' own.map >/dev/null
test -z "$(nm -u own)" && test -z "$(nm -u pie)"
readelf -lW dyn | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
for k in ref own pie; do timeout --kill-after=1s 10s env -i LC_ALL=C "./$k" >"$k.out"; done
cmp ref.out own.out; cmp ref.out pie.out
timeout --kill-after=1s 10s env -i LC_ALL=C ./dyn no-request >dyn.out
timeout --kill-after=1s 10s env -i LC_ALL=C "$MUSL_SO" ./dyn no-request >hosted.out
head -n1 ref.out | cmp - dyn.out
cmp dyn.out hosted.out
cat ref.out
sha256sum pair.o
