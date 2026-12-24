#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname "$0")" && pwd)
source "$here/../../tools/env.sh"
core=$(realpath "${1:-$ROOT/target/velc}")
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
m="$MUSL_PREFIX/lib"
"$MUSL_PREFIX/bin/musl-gcc" -std=c11 -O2 -fno-builtin -Wall -Wextra -Werror -fPIE -c "$here/fixture.c" -o "$t/same.o"
ld -static -z noexecstack "$m/crt1.o" "$t/same.o" "$m/libc.a" -o "$t/ref"
ld -static -z noexecstack "$core/crt1.o" "$t/same.o" "$core/libvelc.a" -o "$t/native"
"$MUSL_PREFIX/bin/musl-gcc" -pie "-Wl,--dynamic-linker,$core/libc.so" "$t/same.o" -o "$t/owned"
for file in ref native; do
  test -z "$(nm -u "$t/$file")"
  if readelf -lW "$t/$file" | grep -Eq 'INTERP|DYNAMIC'; then exit 1; fi
done
readelf -lW "$t/owned" | grep -F "[Requesting program interpreter: $core/libc.so]" >/dev/null
test "$(readelf -dW "$t/owned" | grep -c '(NEEDED).*\[libc.so\]')" = 1
for mode in ref native owned; do
    timeout --kill-after=1s 8s env -i LC_ALL=C "$t/$mode" >"$t/$mode.out"
    cmp "$t/ref.out" "$t/$mode.out"
done
for lib in "$m/libc.a" "$core/libvelc.a" "$m/libc.so" "$core/libc.so"; do
    readelf -Ws "$lib" | awk '$NF=="ctermid" && $4=="FUNC" && $5=="GLOBAL" && $6=="DEFAULT" && $7!="UND"{ok++}END{exit !ok}'
done
for headers in "$MUSL_PREFIX/include" "$ROOT/abi/musl/include"; do
  printf '#include <stdio.h>\n_Static_assert(L_ctermid == 20, "limit");\nchar *(*p)(char*) = ctermid;\n' |
      cc -x c -std=c11 -D_POSIX_C_SOURCE=200809L -nostdinc -I"$headers" -Werror -fsyntax-only -
  printf '#include <stdio.h>\nstatic_assert(L_ctermid == 20);\nchar *(*p)(char*) = ctermid;\n' |
      c++ -x c++ -std=c++17 -D_POSIX_C_SOURCE=200809L -nostdinc -I"$headers" -Werror -fsyntax-only -
  printf '#include <stdio.h>\n#ifdef L_ctermid\n#error not ISO C\n#endif\n' |
      cc -U_GNU_SOURCE -U_DEFAULT_SOURCE -x c -std=c11 -nostdinc -I"$headers" -Werror -fsyntax-only -
done
cat "$t/native.out"
sha256sum "$t/same.o"
