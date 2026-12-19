#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
core=$(realpath "${1:-$ROOT/target/velc}")
here=$ROOT/tests/wordfree
out=$(mktemp -d); trap 'rm -rf -- "$out"' EXIT
export VELC_OUT="$core"
sdk="$ROOT/tools/velc-cc"
cd "$out"
opts=(-std=c11 -Wall -Wextra -Werror -O2)
bash "$sdk" --velc-dynamic "${opts[@]}" -c "$here/fixture.c" -o pair.o
bash "$sdk" --velc-dynamic "${opts[@]}" -DWATCH_FREE -c "$here/trace.c" -o tracing.o
bash "$sdk" --velc-dynamic "${opts[@]}" -c "$here/trace.c" -o plain.o
"$MUSL_PREFIX/bin/musl-gcc" -static -no-pie -Wl,--wrap=free pair.o tracing.o -o trace-ref
bash "$sdk" -Wl,--wrap=free,-Map=own.map pair.o tracing.o -o trace-own
bash "$sdk" -static-pie pair.o plain.o -o own-pie
bash "$sdk" --velc-dynamic pair.o plain.o -o dyn
grep -F 'libvelc.a(glob.o)' own.map >/dev/null
test -z "$(nm -u trace-own)" && test -z "$(nm -u own-pie)"
readelf -lW dyn | grep -F "Requesting program interpreter: $core/libc.so]" >/dev/null
for name in trace-ref trace-own own-pie dyn; do timeout 8 env -i LC_ALL=C "./$name" >"$name.out"; done
timeout 8 env -i LC_ALL=C "$MUSL_SO" ./dyn >hosted.out
for name in trace-own own-pie dyn hosted; do cmp trace-ref.out "$name.out"; done
ar p "$core/libvelc.a" glob.o >glob.o
ar p "$MUSL_PREFIX/lib/libc.a" wordexp.lo >ref.o
for file in glob.o ref.o "$core/libc.so" "$MUSL_SO"; do
    flags=-Ws; if [[ $file == *.so ]]; then flags=--dyn-syms; fi
    readelf -W "$flags" "$file" | awk '$8=="wordfree"&&$4=="FUNC"&&$5=="GLOBAL"&&$6=="DEFAULT"&&$7!="UND"{n++} END{exit n!=1}'
done
! nm -D --defined-only "$core/libc.so" | grep -E ' [A-Z] wordexp$'
for lang in c c++; do
    cc=cc; std=c11
    if [[ $lang == c++ ]]; then cc=c++; std=c++17; fi
    VELC_CC=$cc bash "$sdk" -x "$lang" -std="$std" -Werror -fsyntax-only "$here/fixture.c"
    printf '#include <wordexp.h>\nint check(void) { return &wordexp != 0; }\n' > absent.c
    if VELC_CC=$cc bash "$sdk" -x "$lang" -std="$std" -Werror -fsyntax-only absent.c >absent.log 2>&1; then exit 1; fi
    grep -F wordexp absent.log >/dev/null
done
cat trace-ref.out
sha256sum pair.o
