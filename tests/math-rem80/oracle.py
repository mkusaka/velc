#!/usr/bin/env python3
import sys
J=1<<63
def decode(e,m):
    exponent=e&32767
    if exponent==32767 or (exponent==0)==bool(m&J):
        return None
    return bool(e&0x8000),m,max(1,exponent)-16446
def encode(m,unit,negative):
    if m==0:return 0x8000 if negative else 0,0
    high=unit+m.bit_length()-1
    if high< -16382:
        e,grid=0,-16445
    else:
        e,grid=high+16383,high-63
    assert e<32767
    if unit>=grid:
        m <<= unit-grid
    else:
        m,r=divmod(m,1<<(grid-unit))
        assert not r
    return e|(0x8000 if negative else 0),m
count=0;max_delta=0
for line in sys.stdin:
    op,xse,xm,yse,ym,ose,om,q=line.split()
    x=decode(int(xse,16),int(xm,16))
    y=decode(int(yse,16),int(ym,16))
    if not x or not y or not y[1]:continue
    sx,ax,ex=x;sy,ay,ey=y
    n=min(ex,ey); max_delta=max(max_delta,abs(ex-ey))
    a,b=(ax<<(ex-n)),(ay<<(ey-n))
    quo,rem=divmod(a,b)
    if op!='0' and (2*rem>b or (2*rem==b and quo&1)):
        rem-=b;quo+=1
    expected=encode(abs(rem),n,sx^(rem<0))
    assert expected==(int(ose,16),int(om,16)),(line,expected)
    if op=='2':
        qm=quo&7
        assert int(q)==(-qm if sx^sy else qm),(line,quo)
    count+=1
print(f"PASS rem80 independent exact dyadic {count} canonical finite records, exponent gap up to {max_delta}")
