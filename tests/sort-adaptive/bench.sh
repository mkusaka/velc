#!/usr/bin/env bash
set -euo pipefail;source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
base=$(realpath "${1:?pre-repair velc artifact directory}");current=$(realpath "${2:-target/velc}");out=$(realpath -m "${3:?new output CSV}")
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT;cc="$MUSL_PREFIX/bin/musl-gcc"
"$cc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c tests/sort-adaptive/fixture.c -o "$d/app.o"
ld -static -z noexecstack "$base/crt1.o" "$d/app.o" "$base/libvelc.a" -o "$d/before";cp "$d/before" "$d/aa";cmp "$d/before" "$d/aa"
ld -static -z noexecstack "$current/crt1.o" "$d/app.o" "$current/libvelc.a" -o "$d/after";"$cc" -static "$d/app.o" -o "$d/musl";cc -no-pie "$d/app.o" -o "$d/glibc"
python3 tests/sort-adaptive/timing.py "$d" "${REPEATS:-13}" "$out"
