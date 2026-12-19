#!/usr/bin/env bash
set -euo pipefail
core=$(realpath "${1:?core}"); ref=$(realpath "${2:?musl-prefix}")
suite=$(realpath "${3:?pinned libc-test}"); cc="$ref/bin/musl-gcc"
[[ $(git -C "$suite" rev-parse HEAD) == 18e28496adee3d84fefdda6efcb9c5b8996a2398 ]]
(cd "$suite"; sha256sum -c --quiet <<'PINS'
11c4e77e50f2def251fb5473e2c1eafe92ca9a631397f7dea6a744224c1dcd22  src/regression/fgetwc-buffering.c
d8f014046c23c2076929b21fd8c812f6c0efbb710e4c4dd969bf529143a98ff9  src/common/utf8.c
efb1ccda4d9de7c83528838eb60357b6e4cf82da14dfaf79c3b68ea866da55d7  src/common/print.c
ed618763ddd503dc076f103c4d03c6f03229900f78b7282cf03feb104b58f85d  src/common/test.h
PINS
)
out=$(mktemp -d)
trap 'rm -rf -- "$out"' EXIT
for mode in static pie;do
 opts=(-fPIC);[[ $mode == pie ]]||opts=(-fno-pie)
 "$cc" -D_POSIX_C_SOURCE=200809L -I"$suite/src/common" "${opts[@]}" -O2 -fno-builtin -c "$suite/src/regression/fgetwc-buffering.c" -o "$out/test.o"
 for obj in utf8 print;do
  "$cc" -D_POSIX_C_SOURCE=200809L -I"$suite/src/common" "${opts[@]}" -O2 -fno-builtin -c "$suite/src/common/$obj.c" -o "$out/$obj.o"
 done
 inputs=("$out/test.o" "$out/utf8.o" "$out/print.o")
 if [[ $mode == static ]];then
  "$cc" -static -no-pie "${inputs[@]}" -o "$out/ref"
  ld -static -z noexecstack "$core/crt1.o" "${inputs[@]}" "$core/libvelc.a" -o "$out/velc"
  for impl in ref velc;do timeout 10 env -i "$out/$impl" >"$out/$impl.stdout" 2>&1;done
 else
  "$cc" -pie "-Wl,--dynamic-linker,$out/provider" "${inputs[@]}" -o "$out/pair"
  readelf -lW "$out/pair" | grep -F "Requesting program interpreter: $out/provider" >/dev/null
  for impl in ref velc;do
   p="$ref/lib/libc.so";[[ $impl == ref ]]||p="$core/libc.so"
   ln -sf "$p" "$out/provider"
   timeout 10 env -i "$out/pair" >"$out/$impl.stdout" 2>&1
  done
 fi
 cmp "$out/ref.stdout" "$out/velc.stdout"
 test ! -s "$out/velc.stdout"
 echo "PASS upstream fgetwc-buffering: unmodified pinned $mode"
done
