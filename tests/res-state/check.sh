#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
cd "$ROOT"
core=$(realpath "$1")
m="$MUSL_PREFIX/lib"
d=$(mktemp -d); trap 'rm -rf -- "$d"' EXIT
base="$ROOT/tests/res-state"
(cd "$VELC_REFS/musl-1.2.6" && sha256sum -c --quiet "$base/pinned-source.sha256")
for lang in c c++; do
  cc=cc; std=c11; [[ $lang = c ]] || { cc=c++; std=c++17; }
  for feat in __VELC_TEST_NO_FEATURE _POSIX_C_SOURCE=200809L _XOPEN_SOURCE=700 _GNU_SOURCE; do
    for side in ref owner; do
      h="$MUSL_PREFIX/include"; [[ $side = ref ]] || h="$ROOT/abi/musl/include"
      "$cc" -x "$lang" -std="$std" -D"$feat" -Wall -Wextra -Werror \
        -nostdinc -ffreestanding -isystem "$h" -c "$base/sdk.c" -o "$d/sdk-$side.o"
    done
    cmp "$d/sdk-ref.o" "$d/sdk-owner.o"
  done
done
cc -nostdinc -isystem abi/musl/include -std=c11 -fno-builtin -fPIE -O2 -Wall -Wextra -Werror \
  -c "$base/fixture.c" -o "$d/app.o"
ld -static -z noexecstack "$m/crt1.o" "$d/app.o" "$m/libc.a" -o "$d/ref"
ld -static -z noexecstack "$core/crt1.o" "$d/app.o" "$core/libvelc.a" -o "$d/native"
ld -pie -z noexecstack --dynamic-linker "$core/libc.so" "$core/Scrt1.o" "$d/app.o" -L"$core" -lc -o "$d/pie"
[[ $(readelf -dW "$d/pie" | awk '$2=="(NEEDED)" {print $NF}') = '[libc.so]' ]]
for elf in "$d/ref" "$d/native"; do
  test -z "$(nm -u "$elf")"
  if readelf -lW "$elf" | grep 'INTERP'; then exit 31; fi
done
for elf in "$m/libc.so" "$core/libc.so" "$d/ref" "$d/native"; do
  table=--dyn-syms
  [[ $elf != "$d/"* ]] || table=--syms
  readelf "$table" -W "$elf" | awk '
    $8 ~ /^(__res_state|res_init)$/ && $4 == "FUNC" && $5 == "GLOBAL" && $6 == "DEFAULT" && $7 != "UND" { seen[$8]++; addr[$2]++ }
    END { if (length(seen)!=2 || length(addr)!=2) exit 1; for (k in seen) if(seen[k]!=1) exit 1 }
  '
done
"$d/ref" > "$d/ref.log"
"$d/native" > "$d/a.log"
"$d/pie" > "$d/b.log"
"$m/libc.so" "$d/pie" > "$d/c.log"
for r in a b c; do cmp "$d/ref.log" "$d/$r.log"; done
sha256sum "$d/app.o"
cat "$d/ref.log"
