#!/usr/bin/env bash
set -euo pipefail
here=$(cd -- "$(dirname "$0")" && pwd)
source "$here/../../tools/env.sh"
core=$(realpath "${1:-$ROOT/target/velc}")
t=$(mktemp -d); trap 'rm -rf -- "$t"' EXIT
m="$MUSL_PREFIX/lib"
for shape in inject live; do
  "$MUSL_PREFIX/bin/musl-gcc" -std=c11 -O2 -Wall -Wextra -Werror -fPIE -fno-builtin -c "$here/$shape.c" -o "$t/$shape.o"
  for owner in musl velc; do
    crt="$m/crt1.o"; lib="$m/libc.a"; wrap=()
    if [[ $owner == velc ]]; then crt="$core/crt1.o"; lib="$core/libvelc.a"; fi
    if [[ $shape == inject ]]; then wrap=(--wrap=getpriority --wrap=setpriority); fi
    ld -static -z noexecstack "${wrap[@]}" -Map="$t/$shape-$owner.map" "$crt" "$t/$shape.o" "$lib" -o "$t/$shape-$owner"
    sed -n 's/^LOAD //p' "$t/$shape-$owner.map"|cmp - <(printf '%s\n' "$crt" "$t/$shape.o" "$lib")
    test -z "$(nm -u "$t/$shape-$owner")"
    if readelf -lW "$t/$shape-$owner"|grep -Eq 'INTERP|DYNAMIC'; then exit 1; fi
  done
done
"$MUSL_PREFIX/bin/musl-gcc" -pie "-Wl,--dynamic-linker,$t/owner" "$t/live.o" -o "$t/live-pie"
test "$(readelf -dW "$t/live-pie"|grep -c '(NEEDED).*\[libc.so\]')" = 1
pie=$(sha256sum <"$t/live-pie")
for owner in musl velc; do
  timeout --kill-after=1s 8s env -i LC_ALL=C "$t/inject-$owner" >"$t/inject-$owner.out"
  driver="$m/libc.so"; if [[ $owner == velc ]]; then driver="$core/libc.so"; fi
  ln -sfn "$driver" "$t/owner"
  for arm in "$owner" pie; do
    s=0
    timeout --kill-after=1s 8s env -i LC_ALL=C "$t/live-$arm" >"$t/live-$owner-$arm.out" || s=$?
    case $s in
      0) ;;
      77) if [[ ${REQUIRE_REAL:-1} == 1 ]]; then cat "$t/live-$owner-$arm.out"; exit 77; fi;;
      *) exit "$s";;
    esac
    printf '%s\n' "$s" >"$t/live-$owner-$arm.status"
    cmp "$t/live-musl-musl.status" "$t/live-$owner-$arm.status"
    cmp "$t/live-musl-musl.out" "$t/live-$owner-$arm.out"
    test "$(sha256sum <"$t/live-pie")" = "$pie"
  done
done
cmp "$t/inject-musl.out" "$t/inject-velc.out"
for lib in "$m/libc.a" "$core/libvelc.a" "$m/libc.so" "$core/libc.so"; do
  readelf -Ws "$lib"|awk '$8=="nice" && $4=="FUNC" && $5=="GLOBAL" && $6=="DEFAULT" && $7!="UND"{n++} END{exit !n}'
done
for inc in "$MUSL_PREFIX/include" "$ROOT/abi/musl/include"; do
   for lang in c c++; do
    printf '#include <unistd.h>\nint(*p)(int)=nice;\n' |cc -x "$lang" -D_XOPEN_SOURCE=700 -nostdinc -I"$inc" -Wall -Wextra -Werror -fsyntax-only -
    if printf '#include <unistd.h>\nint(*p)(int)=nice;\n' |cc -x "$lang" -U_GNU_SOURCE -D_POSIX_C_SOURCE=200809L -nostdinc -I"$inc" -Wall -Wextra -Werror -fsyntax-only - 2>"$t/no"; then exit 1; fi
    grep -F nice "$t/no" >/dev/null
   done
done
cat "$t/inject-velc.out" "$t/live-velc-velc.out"
sha256sum "$t/inject.o" "$t/live.o"
