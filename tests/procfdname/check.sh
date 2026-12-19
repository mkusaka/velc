#!/bin/bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
r=$(realpath "$1"); m="$MUSL_PREFIX/lib"; d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
CC="$MUSL_PREFIX/bin/musl-gcc"
"$CC" -std=c11 -O2 -fPIE -Wall -Wextra -Werror -c tests/procfdname/fixture.c -o "$d/a.o"
"$CC" -std=c11 -O2 -fPIE -Wall -Wextra -Werror -DPUBLIC_ONLY -c tests/procfdname/fixture.c -o "$d/p.o"
ld -static -z noexecstack "$m/crt1.o" "$d/a.o" "$m/libc.a" -o "$d/pin"
ld -static -z noexecstack "$r/crt1.o" "$d/a.o" "$r/libvelc.a" -o "$d/velc"
ld -pie -z noexecstack --dynamic-linker "$d/provider" "$r/Scrt1.o" "$d/p.o" -L"$r" -lc -o "$d/pie"
[[ $(readelf -dW "$d/pie"|awk '$2=="(NEEDED)"{print $NF}') = '[libc.so]' ]]
ar p "$m/libc.a" procfdname.lo >"$d/ref.o"
ar p "$r/libvelc.a" procfd.o >"$d/native.o"
for f in "$d/ref.o" "$d/native.o" "$d/pin" "$d/velc" "$m/libc.so" "$r/libc.so";do
   b=GLOBAL;v=HIDDEN
   if [[ $f == *.so ]]; then
       b=LOCAL;v=DEFAULT
       readelf --dyn-syms -W "$f" >"$d/dyn"; ! grep -Fq __procfdname "$d/dyn"
   fi
   readelf -Ws "$f" | awk -v b="$b" -v v="$v" '$8=="__procfdname"&&$3>0&&$4=="FUNC"&&$5==b&&$6==v&&$7!="UND"{++i} END{exit i!=1}'
done
for f in pin velc;do timeout 10 env -i LC_ALL=C "$d/$f" >"$d/$f.log";done
cmp "$d/pin.log" "$d/velc.log"
sha=$(sha256sum "$d/pie")
for f in "$m/libc.so" "$r/libc.so";do
    ln -sfn "$f" "$d/provider"
    timeout 10 env -i LC_ALL=C "$d/pie" >"$d/p.log"
    cmp "$d/pin.log" "$d/p.log"
    [[ $(sha256sum "$d/pie") == "$sha" ]]
done
echo "PASS internal procfd static ABI, 8,224 exact decimal+NUL/canaries, same public PIE; $(cat "$d/p.log")"
