#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
here="$ROOT/tests/fgets-batch"
core=$(realpath "${1:-$ROOT/target/velc}")
musl="$MUSL_PREFIX"
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
export VELC_OUT="$core"
sdk="$ROOT/tools/velc-cc"
cd "$out"
bash "$sdk" --velc-dynamic -std=c11 -Wall -Wextra -Werror -O2 -c "$here/fixture.c" -o pair.o
"$musl/bin/musl-gcc" -static -no-pie pair.o -o ref
bash "$sdk" -Wl,-Map=own.map pair.o -o own
bash "$sdk" --velc-dynamic pair.o -o dyn
grep -F 'libvelc.a(stdio.o)' own.map >/dev/null
test -z "$(nm -u own)"
readelf -lW dyn | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
for k in ref own dyn; do timeout --kill-after=1s 12s env -i LC_ALL=C "./$k" >"$k.out"; done
timeout --kill-after=1s 12s env -i LC_ALL=C "$musl/lib/libc.so" ./dyn >hosted.out
for k in own dyn hosted; do cmp ref.out "$k.out"; done
grep -Fxq "fgets bounded cached lines, partial error, cap and EOF: 21873" ref.out
cat ref.out
