#!/bin/bash
set -euo pipefail
[[ $# == 4 ]] || { echo "usage: $0 S55_TARGET VERIFIED_OBJECT ORDINARY_OBJECT CPU" >&2; exit 2; }
OLD=$(realpath "$1"); V=$(realpath "$2"); R=$(realpath "$3"); CPU=$4
cd -- "$(dirname -- "$0")"
mkdir -p build
hash() { sha256sum "$1" | cut -d' ' -f1; }
[[ $(hash "$OLD/libvelc.a") == be5e68ddbe5b35a6ae56ecea955c2f675d5071570f4ce4426cc263850f0649b7 ]]
[[ $(hash "$V") == f5228266c55c68f499ecd285e93a9ae9d725a6ba59d7e64664dd30ebe54f6107 ]]
cmp "$V" "$R"
if [[ ! -f build/bench.o ]]; then
  gcc -D_GNU_SOURCE -O2 -Wall -Wextra -Werror -fno-builtin -fno-stack-protector -fno-pie -c bench.c -o build/bench.o
fi
[[ $(hash build/bench.o) == aa2c22a0e024802aefb3f186864d96e6bf5c63884cd15e26a88435c7c2224c7f ]]
cp "$OLD/libvelc.a" build/v2.a; cp "$V" build/velc.o
ar r build/v2.a build/velc.o
for tag in old aa v2; do
  a=$OLD/libvelc.a; [[ $tag != v2 ]] || a=build/v2.a
  ld -static -z noexecstack -o build/"$tag" "$OLD/crt1.o" build/bench.o "$a"
done
cmp build/old build/aa
{
  echo "Old archive SHA $(hash "$OLD/libvelc.a")"
  echo "Certified and ordinary v2 member SHA $(hash "$V")"
  sha256sum build/{bench.o,old,aa,v2}
  grep -m1 'model name' /proc/cpuinfo
  gcc --version | sed -n 1p
  ld --version | sed -n 1p
  size build/{old,aa,v2}
  for tag in old aa v2; do
    echo "$tag"; readelf -dW build/"$tag"; readelf -sW build/"$tag" | grep -E 'memccpy|mem_copy_through'
    objdump -d --disassemble=main build/"$tag" | grep 'call.*memccpy'
  done
} > ownership.txt
python3 - "$OLD/libvelc.a" build/v2.a >> ownership.txt <<'PY'
import subprocess, sys
def ar(verb, f, *args): return subprocess.check_output(["ar", verb, f, *args])
a, b = sys.argv[1:]
names = ar("t", a).splitlines()
assert len(names) == len(set(names)) and names == ar("t", b).splitlines()
delta = [n for n in names if ar("p", a, n) != ar("p", b, n)]
assert delta == [b"velc.o"]
print(len(names), "members; only velc.o differs")
print("old memccpy machine code:")
print(subprocess.check_output(["objdump", "-d", "--disassemble=memccpy", "build/old"], text=True))
print("v2 memccpy machine code:")
print(subprocess.check_output(["objdump", "-d", "--disassemble=memccpy", "build/v2"], text=True))
PY
python3 run.py "$CPU"
