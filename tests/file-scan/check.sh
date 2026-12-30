#!/usr/bin/env bash
set -euo pipefail
core=$(realpath "${1:?core}"); ref=$(realpath "${2:?musl-prefix}")
obj=(); for p in "${@:3}"; do obj+=("$(realpath "$p")"); done
cd "$(dirname "$0")"
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
cc="$ref/bin/musl-gcc"
"$cc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fno-pie -c fixture.c -o "$out/c.o"
"$cc" -static -no-pie "$out/c.o" -o "$out/ref"
ld -static -z noexecstack "$core/crt1.o" "$out/c.o" "${obj[@]}" "$core/libvelc.a" -o "$out/velc"
timeout 15 "$out/ref" >"$out/ref.stdout"
timeout 15 "$out/velc" negative >"$out/velc.stdout"
diff -u "$out/ref.stdout" "$out/velc.stdout"
echo "PASS native file scan: fixed memory, real pipe cursor, stdin varargs, failed-read and native mixed binary80 controls"
"$cc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fno-pie -c width-matrix.c -o "$out/matrix.o"
"$cc" -static -no-pie "$out/matrix.o" -o "$out/mref"
ld -static -z noexecstack "$core/crt1.o" "$out/matrix.o" "${obj[@]}" "$core/libvelc.a" -o "$out/mvelc"
timeout 15 "$out/mref" >"$out/mref.stdout"
timeout 15 "$out/mvelc" >"$out/mvelc.stdout"
cmp "$out/mref.stdout" "$out/mvelc.stdout"
[[ $(wc -l < "$out/mvelc.stdout") == 7986 ]]
echo "PASS native file scan: 7986 exact integer cursor records"
"$cc" -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fno-pie -c ../aarch64/scan/windows.c -o "$out/windows.o"
"$cc" -static -no-pie "$out/windows.o" -o "$out/wref"
ld -static -z noexecstack "$core/crt1.o" "$out/windows.o" "${obj[@]}" "$core/libvelc.a" -o "$out/wvelc"
timeout 15 "$out/wref" >"$out/wref.stdout"
timeout 15 "$out/wvelc" >"$out/wvelc.stdout"
diff -u "$out/wref.stdout" "$out/wvelc.stdout"
[[ $(wc -l < "$out/wvelc.stdout") == 448 ]]
echo "PASS native file scan: 448 cookie scan windows"
if (( $# == 2 ));then
 "$cc" -std=c11 -D_GNU_SOURCE -DOWNER -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c fixture.c -o "$out/c.pic.o"
 "$cc" -pie "-Wl,--dynamic-linker,$out/provider" "$out/c.pic.o" -o "$out/pair"
 for impl in ref velc;do
  p="$ref/lib/libc.so";[[ $impl == ref ]]||p="$core/libc.so"
  ln -sf "$p" "$out/provider"
  timeout 15 env -i "$out/pair" "$p" >"$out/$impl.pie.stdout"
 done
 diff -u "$out/ref.pie.stdout" "$out/velc.pie.stdout"
 echo "PASS native file scan: owned interpreter and real FILE symbol providers"
fi
