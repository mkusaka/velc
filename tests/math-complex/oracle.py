from pathlib import Path
import sys
counts=[0,0,0]
for line in Path(sys.argv[1]).read_text().splitlines():
    w,op,*z=line.split()
    w,op=int(w),int(op)
    a,b,ae,be,ra,rb,re,rf=(int(x,16) for x in z)
    if w!=2:
        h=1<<(31 if w==0 else 63)
        inf=0x7f800000 if w==0 else 0x7ff0000000000000
        if op==0: want=(a,0)
        elif op==1: want=(b,0)
        elif op==2: want=(a,b^h)
        else: want=(inf,b&h) if inf in (a&(h-1),b&(h-1)) else (a,b)
        assert want==(ra,rb)
    else:
        # In this independent bit oracle restrict raw x87 transport to
        # canonical finite or canonical infinity. The actual differential
        # matrix also exercises noncanonical encodings and NaN payloads.
        def canon(m,e):
            exp=e&32767
            if exp==32767:return m==(1<<63)
            return bool(exp)==bool(m>>63)
        if not(canon(a,ae) and canon(b,be)):continue
        if op==0:want=(a,0,ae,0)
        elif op==1:want=(b,0,be,0)
        elif op==2:want=(a,b,ae,be^0x8000)
        else:
            want=((1<<63),0,32767,be&0x8000) if 32767 in (ae&32767,be&32767) else (a,b,ae,be)
        assert want==(ra,rb,re,rf)
    counts[w]+=1
assert all(counts)
print("PASS complex independent bit oracle",sum(counts),"cases",counts)
