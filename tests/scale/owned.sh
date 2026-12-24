#!/usr/bin/env bash
set -euo pipefail
source_file=$1
work=$(realpath -m "$2"); mkdir -p "$work"
core=$(realpath "$3")
ref=$(realpath "$4")
cc="$ref/bin/musl-gcc"
chosen="$work/chosen"
"$cc" -std=c11 -DOWNER -O2 -fno-builtin -Wall -Wextra -Werror -fPIC -c "$source_file" -o "$work/smoke.o"
"$cc" -pie "-Wl,--dynamic-linker,$chosen" -o "$work/pair" "$work/smoke.o" -lm
readelf -lW "$work/pair" | grep -Fq "Requesting program interpreter: $chosen"
for impl in musl velc;do
  provider="$ref/lib/libc.so"
  if [[ $impl == velc ]];then provider="$core/libc.so";fi
  ln -sf "$provider" "$chosen"
  timeout 30 env -i "$work/pair" "$provider" >"$work/$impl.out"
done
cmp "$work/musl.out" "$work/velc.out"
test "$(wc -l < "$work/velc.out")" = 51872
echo 'PASS scaling: 51872 exact bits, errno and sticky flags; native interpreter inode ownership'
