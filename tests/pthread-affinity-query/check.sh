#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
stage=$(realpath "${1:-$ROOT/target/velc}"); export VELC_OUT="$stage"; sdk="$ROOT/tools/velc-cc"
tmp=$(mktemp -d); trap 'rm -rf -- "$tmp"' EXIT; cd "$tmp"
"$MUSL_PREFIX/bin/musl-gcc" -fPIC -O2 -std=c11 -Wall -Wextra -Werror -c "$ROOT/tests/pthread-affinity-query/fixture.c" -o query.o
"$MUSL_PREFIX/bin/musl-gcc" -static -no-pie query.o -o ref
bash "$sdk" -Wl,-Map=own.map query.o -o own
bash "$sdk" -static-pie query.o -o pie
bash "$sdk" --velc-dynamic query.o -o dyn
grep -F 'libvelc.a(thread_meta.o)' own.map >/dev/null
test -z "$(nm -u own)" && test -z "$(nm -u pie)"
readelf -lW dyn | grep -F "Requesting program interpreter: $stage/libc.so]" >/dev/null
run() { timeout --kill-after=1s 15s env -i LC_ALL=C "$@"; }
for k in ref own pie dyn; do run "./$k" >"$k.out"; done
run "$MUSL_SO" ./dyn > hosted.out
for k in own pie dyn hosted; do cmp ref.out "$k.out"; done
test "$(wc -l <ref.out)" = 32
cat ref.out
echo "PASS read-only affinity: 32 cases per arm, two wrappers per case"
