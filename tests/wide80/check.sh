#!/usr/bin/env bash
set -euo pipefail
core=$(realpath "${1:?core}"); ref=$(realpath "${2:?musl-prefix}")
obj=(); for p in "${@:3}"; do obj+=("$(realpath "$p")"); done
cd "$(dirname "$0")"
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
cc="$ref/bin/musl-gcc"
"$cc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fno-pie -c fixture.c -o "$out/c.o"
"$cc" -static -no-pie "$out/c.o" -lm -o "$out/ref"
ld -static -z noexecstack "$core/crt1.o" "$out/c.o" "${obj[@]}" "$core/libvelc.a" -o "$out/velc"
timeout 40 env -i "$out/ref" >"$out/ref.stdout" 2>"$out/ref.stderr" || { tail -15 "$out/ref.stderr";exit 1; }
timeout 40 env -i "$out/velc" negative >"$out/velc.stdout" 2>"$out/velc.stderr" || { tail -15 "$out/velc.stderr";exit 1; }
test ! -s "$out/ref.stdout";test ! -s "$out/velc.stdout"
diff -u "$out/ref.stderr" "$out/velc.stderr"
[[ $(wc -l <"$out/velc.stderr") == 2895 ]]
printf 'PASS native wide binary80 printf: %s matched static records\n' "$(wc -l <"$out/velc.stderr")"
if (( $# == 2 ));then
 "$cc" -std=c11 -DOWNER -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c fixture.c -o "$out/c.pic.o"
 "$cc" -pie "-Wl,--dynamic-linker,$out/provider" "$out/c.pic.o" -lm -o "$out/pair"
 for impl in ref velc;do
  p="$ref/lib/libc.so";[[ $impl == ref ]]||p="$core/libc.so"
  ln -sf "$p" "$out/provider"
  timeout 40 env -i "$out/pair" "$p" >"$out/$impl.pie.stdout" 2>"$out/$impl.pie.stderr"
  test ! -s "$out/$impl.pie.stdout"
 done
 diff -u "$out/ref.pie.stderr" "$out/velc.pie.stderr"
 echo "PASS native wide binary80 printf: owned interpreter and actual six providers"
fi
