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
timeout 15 env -i "$out/ref" negative >"$out/ref.stdout" 2>"$out/ref.stderr" || { cat "$out/ref.stderr"; exit 1; }
timeout 15 env -i "$out/velc" negative >"$out/velc.stdout" 2>"$out/velc.stderr" || { cat "$out/velc.stderr"; exit 1; }
test ! -s "$out/ref.stdout";test ! -s "$out/velc.stdout"
diff -u "$out/ref.stderr" "$out/velc.stderr"
[[ $(wc -l <"$out/velc.stderr") == 55 ]]
printf 'PASS native wide FILE: %s matched static records\n' "$(wc -l <"$out/velc.stderr")"
if (( $# == 2 ));then
 "$cc" -std=c11 -DOWNER -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c fixture.c -o "$out/c.pic.o"
 "$cc" -pie "-Wl,--dynamic-linker,$out/provider" "$out/c.pic.o" -o "$out/pair"
 for impl in ref velc;do
  p="$ref/lib/libc.so";[[ $impl == ref ]]||p="$core/libc.so"
  ln -sf "$p" "$out/provider"
  timeout 15 env -i "$out/pair" "$p" >"$out/$impl.pie.stdout" 2>"$out/$impl.pie.stderr"
  test ! -s "$out/$impl.pie.stdout"
 done
 diff -u "$out/ref.pie.stderr" "$out/velc.pie.stderr"
 names="fwide fgetwc getwc getwchar fputwc putwc putwchar ungetwc fgetws fputws __fgetwc_unlocked __fputwc_unlocked fgetwc_unlocked getwc_unlocked getwchar_unlocked fputwc_unlocked putwc_unlocked putwchar_unlocked fgetws_unlocked fputws_unlocked"
 for impl in ref velc;do
  p="$ref/lib/libc.so";[[ $impl == ref ]]||p="$core/libc.so"
  LC_ALL=C readelf --dyn-syms --wide "$p" | awk -v names="$names" '
   BEGIN{n=split(names,w," ");for(i=1;i<=n;i++)want[w[i]]=1}
   ($8 in want){print $8,$4,$5,$6;count++}
   END{if(count!=n)exit 1}
  ' | LC_ALL=C sort >"$out/$impl.symbols"
 done
 cmp "$out/ref.symbols" "$out/velc.symbols"
 echo "PASS native wide FILE: owned interpreter and public symbol providers"
fi
