#!/usr/bin/env bash
set -euo pipefail
core=$(realpath "${1:?core}"); ref=$(realpath "${2:?musl-prefix}")
suite=$(realpath "${3:?pinned libc-test}"); cc="$ref/bin/musl-gcc"
[[ $(git -C "$suite" rev-parse HEAD) == 18e28496adee3d84fefdda6efcb9c5b8996a2398 ]]
(cd "$suite"; sha256sum -c --quiet <<'PINS'
54f6f1daca5fd550eb005881f6aa6acfe5426b8c978fa33864482c9da59ff591  src/functional/swprintf.c
efb1ccda4d9de7c83528838eb60357b6e4cf82da14dfaf79c3b68ea866da55d7  src/common/print.c
ed618763ddd503dc076f103c4d03c6f03229900f78b7282cf03feb104b58f85d  src/common/test.h
PINS
)
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
for mode in static pie;do
 opts=(-fPIC);[[ $mode == pie ]]||opts=(-fno-pie)
 "$cc" -std=c11 -D_POSIX_C_SOURCE=200809L -I"$suite/src/common" "${opts[@]}" -O2 -fno-builtin -c "$suite/src/functional/swprintf.c" -o "$out/regression.o"
 "$cc" -std=c11 -D_POSIX_C_SOURCE=200809L -I"$suite/src/common" "${opts[@]}" -O2 -fno-builtin -c "$suite/src/common/print.c" -o "$out/print.o"
 if [[ $mode == static ]];then
  "$cc" -static -no-pie "$out/regression.o" "$out/print.o" -o "$out/ref"
  ld -static -z noexecstack "$core/crt1.o" "$out/regression.o" "$out/print.o" "$core/libvelc.a" -o "$out/velc"
  for impl in ref velc;do timeout 10 env -i "$out/$impl" >"$out/$impl.stdout" 2>&1;done
 else
  "$cc" -pie "-Wl,--dynamic-linker,$out/provider" "$out/regression.o" "$out/print.o" -o "$out/pair"
  readelf -lW "$out/pair" | grep -F "Requesting program interpreter: $out/provider" >/dev/null
  for impl in ref velc;do
   p="$ref/lib/libc.so";[[ $impl == ref ]]||p="$core/libc.so"
   ln -sf "$p" "$out/provider"
   timeout 10 env -i "$out/pair" >"$out/$impl.stdout" 2>&1
  done
 fi
 cmp "$out/ref.stdout" "$out/velc.stdout"
 test ! -s "$out/velc.stdout"
 echo "PASS upstream functional swprintf: unmodified pinned $mode"
done
