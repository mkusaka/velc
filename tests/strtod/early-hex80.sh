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
    "0x1p-16544","0x1p-16545","0x1p-16546","0x1p-16547","0x1p-20000",
    "0x.1p-16542","0x10p-16550","0x0001.000p-16546","0x4p-16545","0x8p-16546",
    "0X000.ABcp-16550","0x0p-20000","0x.000p-20000","0x.1p-","0x1P+","0x1p",
    "0x1","0x1p-9999999999999999999999999","0x1.000000000000000000000001p-16546",
    "1e-20000","0x1p-16445","0x1p-1000000","0x1p-1000001",
    "0x1."+"0"*62+"1p-16546","0x1."+"0"*63+"1p-16546",
    "0x"+"0"*4090+"1p-16546","0x"+"0"*4084+"1p-16546",
    "0x."+"0"*4090+"1","0x."+"0"*4097+"1",
]
(w/'early-hex80-values.h').write_text('static const char *const hex_values[]={'+','.join(map(json.dumps,vals))+'};\n#define VALUE_COUNT '+str(len(vals))+'u\n')
(w/'values.json').write_text(json.dumps(vals))
PY
cc -nostdinc -isystem abi/musl/include -std=c11 -O2 -Wall -Wextra -Werror -fno-builtin -fPIC -I"$W" -c tests/strtod/early-hex80.c -o "$W/check.o"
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
PYTHONPATH=tests/strtod python3 - "$W" <<'PY'
import gzip,json,re,sys
from pathlib import Path
from underflow_errno import expected
w=Path(sys.argv[1]); vals=json.loads((w/'values.json').read_text())
old=(w/'prior.gz').exists()
def lossy(text):
    """Whether a hexadecimal number has a bit below the smallest subnormal number."""
    m=re.fullmatch(r'0[xX]([\da-fA-F]*)\.?([\da-fA-F]*)(?:[pP]([+-]?\d+))?',text)
    n=int(m[1]+m[2],16) if m else 0
    return n!=0 and int(m[3] or 0)-4*len(m[2])+(n&-n).bit_length()-1 < -16445
pinned=locked=prior_selected=pc64=changed=silent=0
for row in zip(*(gzip.open(w/(tag+'.gz'),'rt') for tag in (('ref','next','prior') if old else ('ref','next'))),strict=True):
    a,b,*p=row
    if a.startswith('rows='):
        assert all(a==r for r in row) and int(a[5:])==pinned+locked
        continue
    # M106: musl leaves errno alone for most of the numbers that are not exact.
    if lossy(vals[int(a.split(':')[3])]):
        given,a=a,expected(a,5,9,10,17)
        silent+=a!=given
    ra,rb=a.strip().split(':'),b.strip().split(':')
    assert ra[:7]==rb[:7],(a,b)
    if int(ra[1])!=1:
        assert ra[:13]==rb[:13] and ra[15:17]==rb[15:17],(a,b)
    loc,pc,rc,cat,run,op,neg=map(int,ra[:7])
    assert tuple(ra[11:13]) == (('04','01') if run>=2*len(vals) else ('00','00'))
    token=vals[cat][:-1] if op>=4 else vals[cat]
    m=re.fullmatch(r'0[xX]([\da-fA-F]*)(?:\.([\da-fA-F]*))?[pP]([+-]?\d+)',token)
    selected=False
    if m:
        whole, frac, raw=m.groups(); frac=frac or ''
        sig=(whole+frac).lstrip('0'); exp=int(raw)
        if 0<len(sig)<=64 and len(token)+neg<=4096 and abs(exp)<=1_000_000:
            order=len(whole)-(len(whole+frac)-len(sig))
            selected=pc in (0,2,3) and ra[16]=='0' and exp+4*order-32<-16573
    if selected:
        pinned+=1
        assert a==b,(vals[cat],a,b)
        if pc==3:
            pc64+=1
            if p:
                prior=p[0].strip().split(':')
                assert prior[:13]==rb[:13] and prior[15:]==rb[15:],(vals[cat],p[0],b)
                assert int(rb[13],16)==(int(prior[13],16)|0x30)
                assert int(prior[14],16)==(int(rb[14],16)|0x30)
                changed+=p[0]!=b
        else:
            prior_selected+=1
            if p: assert p[0]==b,(vals[cat],p[0],b)
    else:
        locked+=1
        if p: assert p[0]==b,(vals[cat],p[0],b)
assert pc64==1664 and prior_selected==3328 and locked==39552 and silent
if old: assert changed==pc64
print(f'PASS scoped early binary80 hex: {pinned} pinned exact ({pc64} full-PC, {prior_selected} reduced-PC), {locked} excluded, {silent} rows with ERANGE where musl leaves errno alone'
      +(f' and prior-locked, {changed} PC64 bank-only rows corrected' if old else ''))
PY
