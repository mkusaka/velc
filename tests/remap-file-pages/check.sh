#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"; cd "$ROOT"
r=$(realpath "${1:-target/velc}")
m="$MUSL_PREFIX/bin/musl-gcc"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
for lang in c c++; do
  case $lang in c) compiler=cc; std=c11;; c++) compiler=c++; std=c++17;; esac
  for profile in _GNU_SOURCE _BSD_SOURCE _POSIX_C_SOURCE=200809L; do
    for headers in "$MUSL_PREFIX/include" abi/musl/include; do
      "$compiler" -x "$lang" -std="$std" -U_GNU_SOURCE -D"$profile" -Wall -Wextra -Werror -nostdinc -I"$headers" -c tests/remap-file-pages/sdk.c -o "$d/sdk.o"
    done
  done
done
"$m" -O2 -fPIE -Wall -Wextra -Werror -c tests/remap-file-pages/fixture.c -o "$d/app.o"
nm -u "$d/app.o" | grep -Eq ' U remap_file_pages$'
"$m" -static -no-pie "$d/app.o" -o "$d/musl"
ld -static -z noexecstack -Map "$d/velc.map" "$r/crt1.o" "$d/app.o" "$r/libvelc.a" -o "$d/velc"
grep -Fq 'libvelc.a(memadvice.o)' "$d/velc.map"
[[ -z $(nm -u "$d/velc") ]]
for so in "$MUSL_SO" "$r/libc.so"; do
  readelf --dyn-syms -W "$so" | awk '$8=="remap_file_pages" && $4=="FUNC" && $5=="GLOBAL" && $6=="DEFAULT" && $7!="UND"{++n} END{exit n!=1}'
done
ld -pie -z noexecstack --dynamic-linker "$d/loader" "$r/Scrt1.o" "$d/app.o" -L"$r" -lc -o "$d/owned"
[[ $(readelf -dW "$d/owned" | sed -n 's/.*NEEDED.*\[\(.*\)\].*/\1/p') == libc.so ]]
! readelf -lWd "$r/libc.so" | grep -Eq 'NEEDED|INTERP'
digest=$(sha256sum "$d/owned")
for owner in musl velc; do
  so="$MUSL_SO"; if [[ $owner == velc ]]; then so="$r/libc.so"; fi
  ln -sfn "$(realpath "$so")" "$d/loader"
  timeout 10 env -i LC_ALL=C "$d/$owner" >"$d/$owner.static"
  timeout 10 env -i LC_ALL=C "$d/owned" >"$d/$owner.pie"
  [[ $(sha256sum "$d/owned") == "$digest" ]]
  cmp "$d/musl.static" "$d/$owner.static"
  cmp "$d/musl.static" "$d/$owner.pie"
done
echo "PASS remap_file_pages: $(cat "$d/velc.pie"); same-C static and same PIE"
