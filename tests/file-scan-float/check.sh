#!/usr/bin/env bash
set -euo pipefail
core=$(realpath "${1:?core}"); ref=$(realpath "${2:?musl-prefix}")
obj=(); for p in "${@:3}"; do obj+=("$(realpath "$p")"); done
cd "$(dirname "$0")"
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
cc="$ref/bin/musl-gcc"
"$cc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fno-pie -c fixture.c -o "$out/c.o"
"$cc" -static -no-pie -Wl,--wrap=malloc,--wrap=realloc,--wrap=free "$out/c.o" -lm -o "$out/ref"
ld -static -z noexecstack --wrap=malloc --wrap=realloc --wrap=free "$core/crt1.o" "$out/c.o" "${obj[@]}" "$core/libvelc.a" -o "$out/velc"
timeout 15 "$out/ref" >"$out/ref.stdout"
timeout 15 "$out/velc" negative >"$out/velc.stdout"
diff -u "$out/ref.stdout" "$out/velc.stdout"
[[ $(wc -l <"$out/velc.stdout") == 1249 ]]
printf 'PASS native floating FILE scan: %s paired static observations\n' "$(wc -l <"$out/velc.stdout")"
if (( $# == 2 ));then
 "$cc" -std=c11 -D_GNU_SOURCE -DOWNER -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c fixture.c -o "$out/c.pic.o"
 "$cc" -pie "-Wl,--dynamic-linker,$out/provider" "$out/c.pic.o" -lm -o "$out/pair"
 for impl in ref velc;do
  p="$ref/lib/libc.so";[[ $impl == ref ]]||p="$core/libc.so"
  ln -sf "$p" "$out/provider"
  timeout 15 env -i "$out/pair" "$p" >"$out/$impl.pie.stdout"
 done
 diff -u "$out/ref.pie.stdout" "$out/velc.pie.stdout"
 echo "PASS native floating FILE scan: owned interpreter and real FILE symbol providers"
fi
