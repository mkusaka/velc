#!/usr/bin/env bash
# Optional native comparison. Run with the MUSL and SDK of tools/lab/work.sh command.
set -euo pipefail
d=$(mktemp -d)
trap 'rm -rf -- "$d"' EXIT
lib=$SDK/lib
archive=libc.a
if [[ -f $SDK/libvelc.a ]]; then lib=$SDK; archive=libvelc.a; fi
lscpu | grep -E 'Architecture:|Model name:|^CPU\(s\):'
flags=(-O2 -std=c11 -Wall -Werror -fno-builtin -fno-pie -fno-stack-protector -fno-asynchronous-unwind-tables)
link=(-static -no-pie -Wl,--build-id=none)
for kind in link time; do
    define=()
    if [[ $kind == link ]]; then define=(-DLINK_ONLY); fi
    src=tests/alloc-contention/classes.c
    gcc "${flags[@]}" "${define[@]}" -nostdinc -isystem "$MUSL/include" -c "$src" -o "$d/main.o"
    for side in musl velc; do
        where=$MUSL/lib; ar=libc.a
        if [[ $side == velc ]]; then where=$lib; ar=$archive; fi
        gcc "${link[@]}" -nostdlib "$where/crt1.o" "$d/main.o" -Wl,--start-group "$where/$ar" -lgcc -lgcc_eh -Wl,--end-group -o "$d/$side"
    done
    gcc "${flags[@]}" "${define[@]}" "$src" "${link[@]}" -pthread -o "$d/glibc"
    for side in velc musl glibc; do
        echo "$kind $side"
        if [[ $kind == link ]]; then size "$d/$side"; fi
        "$d/$side"
    done
done
