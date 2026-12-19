#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
core=$(realpath "${1:-target/velc}")
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
export VELC_OUT="$core"
sdk="$ROOT/tools/velc-cc"
cd "$out"
bash "$sdk" --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -c "$ROOT/tests/capget/query.c" -o pair.o
"$MUSL_PREFIX/bin/musl-gcc" -static -no-pie pair.o -o ref
bash "$sdk" -Wl,-Map=own.map pair.o -o own
bash "$sdk" --velc-dynamic pair.o -o dyn
test -z "$(nm -u own)"
grep -F 'libvelc.a(identity.o)' own.map >/dev/null
readelf -lW dyn | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
for name in ref own dyn; do timeout 8 env -i LC_ALL=C "./$name" >"$name.out"; done
timeout 8 env -i LC_ALL=C "$MUSL_SO" ./dyn >hosted.out
for name in own dyn hosted; do cmp ref.out "$name.out"; done
ar p "$core/libvelc.a" identity.o >identity.o
ar p "$MUSL_PREFIX/lib/libc.a" cap.lo >reference.o
for file in identity.o reference.o "$core/libc.so" "$MUSL_SO"; do
    flags=-Ws; if [[ $file == *.so ]]; then flags=--dyn-syms; fi
    readelf -W "$flags" "$file" | awk '$8=="capget"&&$4=="FUNC"&&$5=="GLOBAL"&&$6=="DEFAULT"&&$7!="UND"{n++} END{exit n!=1}'
done
cat ref.out
sha256sum pair.o
