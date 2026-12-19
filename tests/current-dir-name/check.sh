#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh";cd "$ROOT"
r=$(realpath "${1:-target/velc}");m="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d);trap 'rm -rf -- "$d"' EXIT
cc -std=c11 -fPIE -fno-builtin -O2 -Wall -Wextra -Werror -nostdinc -Iabi/musl/include -c tests/current-dir-name/fixture.c -o "$d/fixture.o"
"$m" -static -no-pie "$d/fixture.o" -o "$d/musl"
ld -static -z noexecstack -Map "$d/link.map" "$r/crt1.o" "$d/fixture.o" "$r/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(posix.o)' "$d/link.map"
[[ -z $(nm -u "$d/velc") ]]
! readelf -ldW "$r/libc.so" "$d/velc"|grep -Eq 'NEEDED|INTERP'
"$m" -pie "-Wl,--dynamic-linker,$d/ld.so" "$d/fixture.o" -o "$d/pie"
[[ $(readelf -dW "$d/pie"|sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p') == libc.so ]]
h=$(sha256sum "$d/pie")
for p in musl velc;do
 so="$MUSL_SO";[[ $p != velc ]] || so="$r/libc.so"
 ln -sfn "$(realpath "$so")" "$d/ld.so"
 readelf --dyn-syms -W "$so"|awk '$8=="get_current_dir_name" && $4=="FUNC" && $5=="GLOBAL" && $6=="DEFAULT"{n++} END{exit n!=1}'
 for f in static pie;do
  x="$d/$p";[[ $f != pie ]] || x="$d/pie"
  mkdir "$d/$p-$f";(cd "$d/$p-$f" && timeout 10 env -i LC_ALL=C "$x") >"$d/$p-$f.out"
  cmp "$d/musl-static.out" "$d/$p-$f.out";[[ $(wc -l < "$d/$p-$f.out") == 10 && $(sha256sum "$d/pie") == "$h" ]]
 done
done
"$m" -std=c11 -fPIE -O2 -Wall -Wextra -Werror -c tests/current-dir-name/fault.c -o "$d/fault.o"
ld -static -z noexecstack --wrap=strdup "$r/crt1.o" "$d/fault.o" "$r/libvelc.a" -o "$d/fault"
(cd "$d" && timeout 8 env -i LC_ALL=C "$d/fault")
for inc in "$MUSL_PREFIX/include" abi/musl/include;do
 for pair in cc:c11 c++:c++17;do
  ccarg=${pair%:*}; st=${pair#*:};lang=c;[[ "$ccarg" = cc ]] || lang=c++
  printf '#include <unistd.h>\nchar *(*volatile observed)(void)=get_current_dir_name;\n' > "$d/sdk.c"
  "$ccarg" -x "$lang" -std="$st" -D_GNU_SOURCE -Wall -Werror -nostdinc -I"$inc" -c "$d/sdk.c" -o "$d/sdk.o"
  if "$ccarg" -x "$lang" -std="$st" -U_GNU_SOURCE -D_POSIX_C_SOURCE=200809L -Werror -nostdinc -I"$inc" -c "$d/sdk.c" -o "$d/strict.o" 2>"$d/missing";then exit 1;fi
  grep -Fq 'get_current_dir_name' "$d/missing"
 done
done
echo 'PASS get_current_dir_name: ten exact private-directory rows, logical spelling only for matching device+inode, owned duplicate and ENOMEM; GNU-only C/C++'
