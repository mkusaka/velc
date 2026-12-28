#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
C=$(realpath "${1:-$ROOT/target/velc}"); P=${2:-}; M=$(realpath "${3:-$MUSL_PREFIX/lib}")
if [[ -n $P ]];then P=$(realpath "$P");fi
cd "$ROOT"
W=$(mktemp -d); trap 'rm -rf "$W"' EXIT
python3 - "$W/s65-values.h" <<'PY_GEN'
from pathlib import Path
from decimal import Decimal,localcontext
from fractions import Fraction
import sys
v=[]
for k in ('0.5','1','1.5','2'):
    for t in (-1,0,1):
        with localcontext() as c:
            c.prec=12200
            x=Decimal(k)*Decimal(2)**-16445
            if t==0:
                v.append(str(x.normalize()))
                continue
            c.prec=112
            y=x*(1+Decimal(t)*Decimal('1e-45'))
            assert (Fraction(y)>Fraction(x))==(t>0)
            v.append(str(y))
# Fixed independently justified exponent-window controls. First two are
# strictly below e=-16446; last two above e=-16445. None are exact ties.
with localcontext() as c:
    c.prec=112
    unit=Decimal(2)**-16445
    locked=[str(unit*Decimal(k)) for k in ('0.3','0.49','2.1','3.9')]
    bounds=[Fraction(2)**-16446,Fraction(2)**-16444]
    assert all(Fraction(x)<bounds[0] for x in locked[:2])
    assert all(Fraction(x)>bounds[1] for x in locked[2:])
def arr(n,items):
    return 'static const char *const '+n+'[]={'+','.join('"'+x+'"' for x in items)+'};\n'
Path(sys.argv[1]).write_text(arr('values',v)+arr('excluded',locked))
PY_GEN
for suite in s65-floor s65-floor-stack;do
 cc -nostdinc -isystem abi/musl/include -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -I"$W" -c tests/strtod/"$suite".c -o "$W/check.o"
 tags=(ref next)
 if [[ $suite == s65-floor && -n $P ]];then tags+=(old);fi
 for tag in "${tags[@]}"; do
   case $tag in ref) lib=$M;;next) lib=$C;; *) lib=$P;;esac
   archive=libvelc.a; [[ $tag != ref ]] || archive=libc.a
   ld -static -z noexecstack -o "$W/$tag" "$lib/crt1.o" "$W/check.o" "$lib/$archive"
   "$W/$tag"|gzip -n >"$W/$tag.gz"
 done
 ld -pie -z noexecstack --dynamic-linker "$C/libc.so" -o "$W/pair" "$C/Scrt1.o" "$W/check.o" -L"$C" -lc
 [[ $(readelf -dW "$W/pair" | awk '$2=="(NEEDED)"{print $NF}') == '[libc.so]' ]]
 "$W/pair"|cmp <(zcat "$W/next.gz") -
 "$M/libc.so" "$W/pair"|cmp <(zcat "$W/ref.gz") -
 if [[ $suite == s65-floor-stack ]]; then cmp "$W/ref.gz" "$W/next.gz";zcat "$W/ref.gz";continue;fi
 PYTHONPATH=tests/strtod python3 - "$W" <<'PY'
import gzip,sys
from itertools import zip_longest
from underflow_errno import expected
from pathlib import Path
p=Path(sys.argv[1])
old=(p/'old.gz').is_file()
tags=('ref','next','old') if old else ('ref','next')
x=y=fix=new=0
for row in zip_longest(*(gzip.open(p/(f+'.gz'),'rt') for f in tags)):
 assert all(v is not None for v in row)
 r,c=row[:2]
 if r.startswith('rows='): assert all(r==v for v in row); continue
 t=r.split(':'); i=int(t[4]); new_selection=int(t[1]) in (0,2) and i<32 and i%16 in (0,12,13)
 selected=new_selection or (int(t[1]) in (0,2) and i<32 and i%16 in (2,3,5,6,8,9))
 if selected:
    assert expected(r)==c,(r,c); x+=1; new+=new_selection
    if old:fix+=c!=row[2]
 else:
    if old:assert c==row[2],(c,row[2])
    y+=1
assert x==1152 and new==384 and y==3840
if old:assert fix
print(f'PASS zero/one-bit binary80: {x} pinned exact (768 original, {new} newly admitted); {y} excluded from the pinned parity claim'
      +(f'; excluded prior-locked, {fix} prior differences repaired' if old else ''))
PY
done
