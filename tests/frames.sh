#!/usr/bin/env bash
# usage: tests/frames.sh LIB MUSL_PREFIX
# The fixtures that the premises of the C entries name: guard pages, read-only
# pages and shared views. Each prints the same with musl and with Velc, in a
# static program and in one PIE under either loader.
set -euo pipefail
here=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
lib=$(realpath "${1:?Velc archive and interpreter directory}")
musl=$(realpath "${2:?musl prefix}")
archive=$lib/libvelc.a
if [[ ! -f $archive ]]; then archive=$lib/libc.a; fi
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
cc=$musl/bin/musl-gcc
# One name in a line, so that parallel additions merge.
names=(
    strings/token-frame
    strings/zero-frame
    strings/substring-guard
    strings/append-frame
    strings/copy-pad
    strings/key-mask
    wide/bounded-length
    wide/copy-frame
    wmem/fill-frame
    pointer-return/forward-frame
    civil/frame
    search/queue-frame
    wire/read-frame
    stdio-ext/config-frame
    stdio-ext/status-frame
    strings/bcmp-frame
    math-edges/nan-frame
    exit-registry/finalize-frame
)
for name in "${names[@]}"; do
    d=$out/${name//\//-}
    mkdir "$d"
    "$cc" -std=gnu11 -O2 -fPIC -fno-builtin -Wall -Wextra -Werror -c "$here/$name.c" -o "$d/test.o"
    "$cc" -static -no-pie "$d/test.o" -o "$d/musl"
    gcc -static -no-pie -nostdlib -o "$d/velc" "$lib/crt1.o" "$d/test.o" \
        -Wl,--start-group "$archive" -lgcc -lgcc_eh -Wl,--end-group
    "$cc" -pie "$d/test.o" -o "$d/pair"
    "$d/musl" > "$d/expected"
    [[ -s $d/expected ]]
    "$d/velc" | cmp "$d/expected" -
    "$musl/lib/libc.so" "$d/pair" | cmp "$d/expected" -
    "$lib/libc.so" "$d/pair" | cmp "$d/expected" -
    tail -n 1 "$d/expected"
done
