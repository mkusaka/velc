#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")"
r=$(cd ../.. && pwd); source "$r/tools/env.sh"
r=${VELC_ROOT:-$r}
tools=${MUSL_PREFIX:?}/bin/musl-gcc
elf=${VELC_ELF_DIR:-$r/target/velc}
v=$(dirname "$(realpath "$(command -v verus)")")
mkdir -p bench
o=(--crate-name velc_strtod --edition 2024 --crate-type lib -Copt-level=3 -Cpanic=abort -Crelocation-model=pic -Ccodegen-units=1 --emit=obj "${VELC_FP_SOURCE:-$r/crates/velc-strtod/src}/standalone.rs")
verus --no-cheating --compile "${o[@]}" -o bench/fast.o
rustc "${o[@]}" --extern "vstd=$v/libvstd.rlib" -L"dependency=$v" -o bench/rustc.o
cmp bench/fast.o bench/rustc.o
cp "${VELC_FP_BASE_OBJECT:?set to pre-fast-path scanner-only verified object}" bench/base.o
"$tools" -O2 -fno-builtin -fno-pie -c benchmark.c -o bench/main.o
ld -static -z noexecstack -Map=bench/base.map -o bench/base "$elf/crt1.o" bench/main.o bench/base.o "$elf/libvelc.a"
ld -static -z noexecstack -Map=bench/fast.map -o bench/fast "$elf/crt1.o" bench/main.o bench/fast.o "$elf/libvelc.a"
"$tools" -static -Wl,-Map,bench/musl.map bench/main.o -o bench/musl
if cc -static -Wl,-Map,bench/glibc.map bench/main.o -o bench/glibc; then withglibc=yes;else withglibc=no; fi
for f in bench/{base,fast,musl}; do test -z "$(nm -u "$f")"; test -z "$(readelf -lW "$f" | grep -E 'INTERP|DYNAMIC' || :)"; done
grep -q 'bench/base.o' bench/base.map; grep -q 'bench/fast.o' bench/fast.map
test "$(grep -o '[^ ]*/libc.a' bench/musl.map | sort -u | wc -l)" -eq 1
cpu=$(awk '/Cpus_allowed_list:/{split($2,a,/[-,]/); print a[1]}' /proc/self/status)
: >bench/records
for i in {1..9}; do
   files=(base fast musl)
   if [[ $withglibc == yes ]]; then files+=(glibc); fi
   for ((j=0;j<${#files[@]};j++)); do
     f=${files[$(((i+j)%${#files[@]}))]}
     taskset -c "$cpu" "bench/$f" | sed "s/^/$i $f /" >>bench/records
   done
done
python3 - <<'PY'
from collections import defaultdict
from statistics import median
groups=defaultdict(list)
sums=defaultdict(set)
for l in open('bench/records'):
 i,lib,g,typ,ticks,loops,result=l.split()
 groups[int(g),typ,lib].append(int(ticks)/int(loops))
 if lib in ('base','fast'): sums[int(g),typ].add(int(result))
assert all(len(s)==1 for s in sums.values()),sums
for g in range(5):
 for typ in ('d','f'):
  print(g,typ," ".join(f'{lib}={median(groups[g,typ,lib]):.2f}' for lib in ('base','fast','musl','glibc') if groups[g,typ,lib]))
PY
grep -m1 'model name' /proc/cpuinfo
sha256sum bench/*o
