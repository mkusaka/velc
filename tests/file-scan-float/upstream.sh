#!/usr/bin/env bash
set -euo pipefail
core=$(realpath "${1:?core}"); ref=$(realpath "${2:?musl-prefix}")
suite=$(realpath "${3:?pinned libc-test}"); cc="$ref/bin/musl-gcc"
[[ $(git -C "$suite" rev-parse HEAD) == 18e28496adee3d84fefdda6efcb9c5b8996a2398 ]]
(cd "$suite"; sha256sum -c --quiet <<'PINS'
c82068858288b72d7bf3b82ac20f0773658a139d1b091b08bff1767baf8512e3  src/functional/fscanf.c
dbc960a6930ed014e2cea97c212ad7f3b24a22ea5ebdfb277d568f303ecbf006  src/functional/ungetc.c
efb1ccda4d9de7c83528838eb60357b6e4cf82da14dfaf79c3b68ea866da55d7  src/common/print.c
ed618763ddd503dc076f103c4d03c6f03229900f78b7282cf03feb104b58f85d  src/common/test.h
PINS
)
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
for name in fscanf ungetc;do
 for mode in static pie;do
  opts=(-fPIC);[[ $mode == pie ]]||opts=(-fno-pie)
  "$cc" -std=c11 -D_POSIX_C_SOURCE=200809L -I"$suite/src/common" "${opts[@]}" -O2 -fno-builtin -c "$suite/src/functional/$name.c" -o "$out/test.o"
  "$cc" -std=c11 -D_POSIX_C_SOURCE=200809L -I"$suite/src/common" "${opts[@]}" -O2 -fno-builtin -c "$suite/src/common/print.c" -o "$out/print.o"
  if [[ $mode == static ]];then
   "$cc" -static -no-pie "$out/test.o" "$out/print.o" -o "$out/ref"
   ld -static -z noexecstack "$core/crt1.o" "$out/test.o" "$out/print.o" "$core/libvelc.a" -o "$out/velc"
   for impl in ref velc;do timeout 10 "$out/$impl" >"$out/$impl.stdout" 2>&1;done
  else
   "$cc" -pie "-Wl,--dynamic-linker,$out/provider" "$out/test.o" "$out/print.o" -o "$out/pair"
   readelf -lW "$out/pair" | grep -F "Requesting program interpreter: $out/provider" >/dev/null
   for impl in ref velc;do
    p="$ref/lib/libc.so";[[ $impl == ref ]]||p="$core/libc.so"
    ln -sf "$p" "$out/provider"
    timeout 10 env -i "$out/pair" >"$out/$impl.stdout" 2>&1
   done
  fi
  cmp "$out/ref.stdout" "$out/velc.stdout"
  test ! -s "$out/velc.stdout"
  echo "PASS upstream functional $name: unmodified pinned $mode"
 done
done
