#!/usr/bin/env bash
set -euo pipefail
core=$(realpath "${1:?core}"); ref=$(realpath "${2:?musl-prefix}")
obj=(); if (( $# == 3 )); then obj=("$(realpath "$3")");fi
cd "$(dirname "$0")"
cc="$ref/bin/musl-gcc"; out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
wraps=(--wrap=malloc --wrap=realloc)
"$cc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fno-pie -c fixture.c -o "$out/c.o"
"$cc" -static -no-pie -Wl,--wrap=malloc,--wrap=realloc "$out/c.o" -o "$out/ref"
ld -static -z noexecstack "${wraps[@]}" "$core/crt1.o" "$out/c.o" "${obj[@]}" "$core/libvelc.a" -o "$out/velc"
timeout 15 "$out/ref" negative >"$out/ref.stdout"
timeout 15 "$out/velc" negative >"$out/velc.stdout"
diff -u "$out/ref.stdout" "$out/velc.stdout"
echo "PASS native memstream: static diff, allocation rollback, flush failure and what follows"
if (( $# == 2 ));then
 "$cc" -std=c11 -D_GNU_SOURCE -DOWNER -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c fixture.c -o "$out/c.pic.o"
 "$cc" -pie "-Wl,--dynamic-linker,$out/provider" -Wl,--wrap=malloc,--wrap=realloc "$out/c.pic.o" -o "$out/pair"
 for impl in ref velc;do
  p="$ref/lib/libc.so";[[ $impl == ref ]]||p="$core/libc.so"
  ln -sf "$p" "$out/provider"
  timeout 15 env -i "$out/pair" "$p" >"$out/$impl.pie.stdout"
 done
 diff -u "$out/ref.pie.stdout" "$out/velc.pie.stdout"
 echo "PASS native memstream: owned interpreter diff and matching actual FILE API owner"
fi
