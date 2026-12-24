#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "$0")/../../tools/env.sh"
C=$(realpath "${1:-$ROOT/target/velc}"); P=${2:-}; M=$(realpath "${3:-$MUSL_PREFIX/lib}")
if [[ -n $P ]];then P=$(realpath "$P");fi
cd "$ROOT"
W=$(mktemp -d); trap 'rm -rf -- "$W"' EXIT
python3 - "$W" <<'PY'
from pathlib import Path
import json,sys
w=Path(sys.argv[1])
vals=[
    "1e-16573","1e-16574","1e-16575","1e-16576","1e-20000",
    "10e-16576",".1e-16574","0001.000e-16575","0.01e-16573",
    "99000e-16578","10000e-16579","1E-00016575",
    "0e-20000","0.000e-20000","0.1e-","1E+","1e","1",
    "1e-9999999999999999999999999","1e9000","1e8222",
    "0x1p-60000","1e-4950","1e-1000000","1e-1000001",
    "1"*320+"e-17000","1"*321+"e-17000",
    "0"*4087+"1e-16575","0"*4090+"1e-16575",
    "0."+"0"*4085+"1e-13000","0."+"0"*4090+"1e-13000",
]
(w/'early-dec80-pc64-values.h').write_text('static const char *const dec_values[]={'+','.join(map(json.dumps,vals))+'};\n#define VALUE_COUNT '+str(len(vals))+'u\n')
(w/'values.json').write_text(json.dumps(vals))
PY
cc -nostdinc -isystem abi/musl/include -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -I"$W" -c tests/strtod/early-dec80-pc64.c -o "$W/check.o"
ld -static -z noexecstack -o "$W/ref" "$M/crt1.o" "$W/check.o" "$M/libc.a"
ld -static -z noexecstack -o "$W/next" "$C/crt1.o" "$W/check.o" "$C/libvelc.a"
ld -pie -z noexecstack --dynamic-linker "$C/libc.so" -o "$W/pair" "$C/Scrt1.o" "$W/check.o" -L"$C" -lc
[[ $(readelf -dW "$W/pair" | awk '$2=="(NEEDED)"{print $NF}') == '[libc.so]' ]]
for v in ref next; do "$W/$v"|gzip -n >"$W/$v.gz"; done
"$W/pair"|cmp <(zcat "$W/next.gz") -
"$M/libc.so" "$W/pair"|cmp <(zcat "$W/ref.gz") -
if [[ -n $P ]];then
  ld -static -z noexecstack -o "$W/prior" "$P/crt1.o" "$W/check.o" "$P/libvelc.a"
  "$W/prior"|gzip -n >"$W/prior.gz"
fi
python3 - "$W" <<'PY'
import gzip,json,re,sys
from pathlib import Path
w=Path(sys.argv[1]); vals=json.loads((w/'values.json').read_text())
old=(w/'prior.gz').exists()
pinned=locked=prior_selected=pc64=changed=0
for row in zip(*(gzip.open(w/(tag+'.gz'),'rt') for tag in (('ref','next','prior') if old else ('ref','next'))),strict=True):
    a,b,*p=row
    if a.startswith('rows='):
        assert all(a==r for r in row) and int(a[5:])==pinned+locked
        continue
    ra,rb=a.strip().split(':'),b.strip().split(':')
    assert ra[:7]==rb[:7],(a,b)
    loc,pc,rc,cat,run,op,neg=map(int,ra[:7])
    assert tuple(ra[11:13]) == (('04','01') if run>=2*len(vals) else ('00','00'))
    token=vals[cat][:-1] if op>=4 else vals[cat]
    m=re.fullmatch(r'(\d*)(?:\.(\d*))?[eE]([+-]?\d+)',token)
    selected=False
    if m:
        whole, frac, raw=m.groups(); frac=frac or ''
        sig=(whole+frac).lstrip('0'); exp=int(raw)
        if 0<len(sig)<=320 and len(token)+neg<=4096:
            order=len(whole)-(len(whole+frac)-len(sig))
            selected=pc in (0,2,3) and ra[16]=='0' and exp+order<-16573
    if selected:
        pinned+=1
        if pc==3:
            pc64+=1
            assert a==b,(vals[cat],a,b)
            prior=p[0].strip().split(':') if p else None
            if prior:
                assert prior[:13]==ra[:13] and prior[15:]==ra[15:],(vals[cat],a,b)
                assert int(ra[13],16)==(int(prior[13],16)|0x30)
                assert int(prior[14],16)==(int(ra[14],16)|0x30)
                changed+=prior!=ra
        else:
            prior_selected+=1
            assert a==b,(vals[cat],a,b)
            if p: assert p[0]==b,(vals[cat],p[0],b)
    else:
        locked+=1
        if p: assert p[0]==b,(vals[cat],p[0],b)
assert pc64==2112 and prior_selected==4224 and locked==38240
if old: assert changed==pc64
print(f'PASS scoped early binary80 decimal: {pinned} pinned exact ({pc64} full-PC, {prior_selected} reduced-PC), {locked} excluded'
      +(f' and prior-locked, {changed} PC64 bank-only rows corrected' if old else ''))
PY
