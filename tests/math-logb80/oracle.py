#!/usr/bin/env python3
import sys
count=0
for line in open(sys.argv[1],encoding='ascii'):
    rc,pc,op,e,m,y,z=line.split()
    e,m,y,z=(int(q,16) for q in (e,m,y,z))
    e&=0x7fff
    lead=1<<63
    if e==0x7fff or (e and m<lead) or not m:continue
    exponent=max(1,e)-16383-63+m.bit_length()-1
    if op=='0':
        assert z==(exponent&0xffffffff),(line,exponent)
    elif exponent==0:
        assert y==0 and z==0,(line,exponent)
    else:
        a=abs(exponent);k=a.bit_length()-1
        assert y==((0x8000 if exponent<0 else 0)|(16383+k)) and z==a<<(63-k),(line,exponent)
    count+=1
print(f"PASS logb80 independent integer exponent {count} finite records")
