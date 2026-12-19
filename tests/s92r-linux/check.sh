#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
core=$(realpath "${1:-target/velc}")
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
export VELC_OUT="$core"
cd "$out"
sdk="$ROOT/tools/velc-cc"
bash "$sdk" --velc-dynamic -std=c11 -O2 -Wall -Wextra -Werror -c "$ROOT/tests/s92r-linux/query.c" -o pair.o
"$MUSL_PREFIX/bin/musl-gcc" -static -no-pie pair.o -o ref
bash "$sdk" -Wl,-Map=own.map pair.o -o own
bash "$sdk" --velc-dynamic pair.o -o dyn
test -z "$(nm -u own)"
grep -F 'libvelc.a(linux.o)' own.map >/dev/null
readelf -lW dyn | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
for n in ref own dyn; do
    timeout 8 env -i LC_ALL=C "./$n" >"$n.out" 2>"$n.err"
    test ! -s "$n.err"
done
timeout 8 env -i LC_ALL=C "$MUSL_SO" ./dyn >hosted.out 2>hosted.err
test ! -s hosted.err
for n in own dyn hosted; do cmp ref.out "$n.out"; done
ar p "$core/libvelc.a" linux.o >own-linux.o
for symbol in prctl arch_prctl personality; do
    ar p "$MUSL_PREFIX/lib/libc.a" "$symbol.lo" >reference.o
    for f in own-linux.o reference.o "$core/libc.so" "$MUSL_SO"; do
        flags=-Ws
        if [[ $f == *.so ]]; then flags=--dyn-syms; fi
        readelf -W "$flags" "$f" | awk -v s="$symbol" '
            $8==s && $4=="FUNC" && $5=="GLOBAL" && $6=="DEFAULT" && $7!="UND"{n++}
            END{exit n!=1}'
    done
done
cat ref.out
sha256sum pair.o
