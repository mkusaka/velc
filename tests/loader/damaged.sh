#!/usr/bin/env bash
# Damaged objects given to dlopen. musl checks less, and may die of them: its
# numbers are printed for comparison only, but it must load the good one as well.
# Then damaged programs. One without a relocation, for instance, dies by itself
# under any linker, so velc may only lose programs that musl loses as well.
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
core=$(realpath "${1:-target/velc}")
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
opts=(-std=c11 -D_GNU_SOURCE -O2 -Wall -Wextra -Werror)
for hash in gnu both; do
    "$MUSL_PREFIX/bin/musl-gcc" "${opts[@]}" -fPIC -shared -nostartfiles tests/loader/damaged-lib.c \
        -Wl,-z,relro,-z,now,-z,text,-z,noexecstack,--hash-style="$hash" -o "$d/$hash.so"
done
"$MUSL_PREFIX/bin/musl-gcc" "${opts[@]}" -fPIE -pie tests/loader/damaged.c \
    -Wl,--dynamic-linker,"$d/interpreter" -o "$d/run"
for hash in gnu both; do
    ln -sf "$MUSL_SO" "$d/interpreter"
    reference=$("$d/run" "$d/$hash.so" "$d/bad.so" quiet) || [[ $reference == *died ]]
    ln -sf "$core/libc.so" "$d/interpreter"
    "$d/run" "$d/$hash.so" "$d/bad.so" v >"$d/log" || { tail -n 20 "$d/log" >&2; exit 1; }
    echo "PASS damaged objects ($hash hash): velc $(tail -n 1 "$d/log"); musl $reference"
done
"$MUSL_PREFIX/bin/musl-gcc" "${opts[@]}" -fPIE -pie tests/loader/damaged-main.c \
    -Wl,-z,relro,-z,now,-z,noexecstack,--dynamic-linker,"$d/interpreter" -o "$d/main"
for name in musl velc; do
    [[ $name = musl ]] && ln -sf "$MUSL_SO" "$d/interpreter" || ln -sf "$core/libc.so" "$d/interpreter"
    "$d/run" "$d/main" "$d/bad" v start >"$d/$name.log" || [[ $(tail -n 1 "$d/$name.log") == *died ]]
    grep kills "$d/$name.log" | sort >"$d/$name.lost" || true
done
comm -13 "$d/musl.lost" "$d/velc.lost" >"$d/only"
if [[ -s $d/only ]]; then echo "programs that only velc loses:" >&2; cat "$d/only" >&2; exit 1; fi
echo "PASS damaged programs: velc $(tail -n 1 "$d/velc.log"); musl $(tail -n 1 "$d/musl.log")"
