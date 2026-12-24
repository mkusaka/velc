#!/usr/bin/env bash
set -euo pipefail
self=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)
musl_so=$(realpath "${1:?Specify pinned musl libc.so}")
candidate=${2:--}
out=${3:-"$self/results"}
mkdir -p -- "$out"
out=$(realpath "$out")
glibc_so=$(realpath "${GLIBC_SO:-$(${CC:-cc} -print-file-name=libc.so.6)}")
musl_cc=${MUSL_CC:-"$(dirname "$(dirname "$musl_so")")/bin/musl-gcc"}
(
    sha256sum "$musl_so" "$glibc_so"
    "${CC:-cc}" --version | sed -n '1p'
    if [[ $candidate != - ]]; then sha256sum "$candidate"; fi
) > "$out/inputs.txt"
flags=(-std=c11 -O2 -fno-builtin -fno-tree-loop-distribute-patterns -Wall -Wextra -Werror)
"${CC:-cc}" "${flags[@]}" "$self/diff.c" -ldl -o "$out/host"
"$musl_cc" "${flags[@]}" "$self/diff.c" -ldl -o "$out/musl"
"$out/host" "$glibc_so" sign 2> "$out/glibc.log"
"$musl_so" "$out/musl" "$musl_so" exact > "$out/musl.values" 2> "$out/musl.log"
if [[ $candidate != - ]]; then
    candidate=$(realpath "$candidate")
    readelf -dW "$candidate" > "$out/candidate.dynamic"
    nm -D --undefined-only "$candidate" > "$out/candidate.undefined"
    if grep -qF '(NEEDED)' "$out/candidate.dynamic" || test -s "$out/candidate.undefined"; then
        echo "candidate unexpectedly requires external library or symbols" >&2
        exit 1
    fi
    "$out/host" "$candidate" exact > "$out/candidate.values" 2> "$out/candidate-glibc-host.log"
    "$musl_so" "$out/musl" "$candidate" exact > "$out/candidate-musl.values" 2> "$out/candidate-musl-host.log"
    cmp "$out/musl.values" "$out/candidate.values"
    cmp "$out/musl.values" "$out/candidate-musl.values"
fi
cat "$out/glibc.log" "$out/musl.log"
if [[ $candidate != - ]]; then
    cat "$out/candidate-glibc-host.log" "$out/candidate-musl-host.log"
fi
printf 'Exact memcmp comparison cases per candidate host: %s\n' "$(wc -l < "$out/musl.values")"
