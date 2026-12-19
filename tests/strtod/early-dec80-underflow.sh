#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
C=$(realpath "${1:-$ROOT/target/velc}"); P=${2:-}; M=$(realpath "${3:-$MUSL_PREFIX/lib}")
if [[ -n $P ]];then P=$(realpath "$P");fi
cd "$ROOT"
W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
cc -nostdinc -isystem abi/musl/include -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -c tests/strtod/early-dec80-underflow.c -o "$W/check.o"
tags=(ref next)
if [[ -n $P ]];then tags+=(old);fi
for tag in "${tags[@]}"; do
  case $tag in ref) lib=$M;archive=libc.a;;next) lib=$C;archive=libvelc.a;;*) lib=$P;archive=libvelc.a;;esac
  ld -static -z noexecstack -o "$W/$tag" "$lib/crt1.o" "$W/check.o" "$lib/$archive"
  "$W/$tag"|gzip -n >"$W/$tag.gz"
done
ld -pie -z noexecstack --dynamic-linker "$C/libc.so" -o "$W/pair" "$C/Scrt1.o" "$W/check.o" -L"$C" -lc
[[ $(readelf -dW "$W/pair"|awk '$2=="(NEEDED)"{print $NF}') == '[libc.so]' ]]
"$W/pair"|cmp <(zcat "$W/next.gz") -
"$M/libc.so" "$W/pair"|cmp <(zcat "$W/ref.gz") -
python3 - "$W" <<'PY'
import gzip,sys
from itertools import zip_longest
from pathlib import Path
p=Path(sys.argv[1]);old=(p/'old.gz').is_file()
tags=('ref','next','old') if old else ('ref','next')
x=y=fix=bits=0
for row in zip_longest(*(gzip.open(p/(f+'.gz'),'rt') for f in tags)):
 assert all(v is not None for v in row)
 r,c=row[:2]
 if r.startswith('rows='): assert all(r==v for v in row); continue
 t=r.split(':'); i=int(t[4]); pc=int(t[1])
 if pc in (0,2) and i<52 and i%13 in (2,3,5,8,12):
  assert r==c,(r,c)
  x+=1
  if old:
   o=row[2];fix+=c!=o; bits+=c.split(':')[12]!=o.split(':')[12]
 else:
  if old:assert c==row[2],(c,row[2])
  y+=1
assert x==1280 and y==8704
if old:assert bits
print(f'PASS early binary80 underflow: {x} pinned exact; {y} excluded from the pinned parity claim'
      +(f'; excluded prior-locked, {fix} repaired including {bits} result images' if old else ''))
PY
