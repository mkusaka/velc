from pathlib import Path
from fractions import Fraction
from collections import Counter
import struct
import sys
import re
sys.set_int_max_str_digits(0)
rows=Path("corpus.txt").read_text().splitlines()
record=struct.Struct("<IBBHQiiii")
mp={name:list(record.iter_unpack(Path(name+".bin").read_bytes())) for name in ("ref","compat","ieee")}
assert all(len(r)==len(rows)*8 for r in mp.values())
J=1<<63

def fraction(text):
    s=text.lstrip(" \t\v\r\f")
    neg=s.startswith("-")
    if s.startswith(("-","+")):s=s[1:]
    found=re.match(r"0[xX](([0-9a-fA-F]+(\.[0-9a-fA-F]*)?)|(\.[0-9a-fA-F]+))([pP]([+-]?\d+))?",s)
    hexes=found is not None
    if not found: found=re.match(r"((\d+(\.\d*)?)|(\.\d+))([eE]([+-]?\d+))?",s)
    if not found:return
    digits,a=found.group(1),int(found.group(6) or "0")
    before,dot,after=digits.partition(".")
    v=int(before+after,16 if hexes else 10)
    e=a-(4 if hexes else 1)*len(after)
    # Clamp absurd exponents conservatively, without changing finite rounding.
    if e>60000:e=60000
    if e< -60000:e=-60000
    radix=2 if hexes else 10
    return (neg,Fraction(v*radix**e,1) if e>=0 else Fraction(v,radix**-e))

def expected(val,mode):
    neg,x=val
    sign=neg<<15
    if not x:return sign,0
    n,d=x.numerator,x.denominator
    e=n.bit_length()-d.bit_length()
    if (n<d<<e if e>=0 else n<<(-e)<d):e-=1
    k=max(e,-16382)-63
    if k>=0:d<<=k
    else:n<<=-k
    q,r=divmod(n,d)
    inf=mode==0 or mode==1 and neg or mode==2 and not neg
    if r and (mode==1 and neg or mode==2 and not neg or mode==0 and (2*r>d or 2*r==d and q&1)):
        q+=1
    if q>=1<<64:q>>=1;e+=1
    if e>16383:return sign+(0x7fff if inf else 0x7ffe),J if inf else (1<<64)-1
    return sign+(0 if q<J else max(e,-16382)+16383),q

oracle=0; numerical=Counter(); diffs=Counter(); examples={}; indep={}
for idx,s in enumerate(rows):
    value=fraction(s)
    for k in range(8):
        j=idx*8+k
        ref,row,ieee=(mp[n][j] for n in ("ref","compat","ieee"))
        assert ref[:3]==row[:3]==ieee[:3]==(idx,k//2,k%2)
        m=k//2
        if value is not None:
            oracle+=1
            ex=expected(value,m)
            if ieee[3:5]!=ex:
                indep.setdefault((m, "hex" if "0x" in s.lower() else "dec"),(s[:140],ieee[3:5],ex))
            if ref[3:5]!=ex:
                numerical[m,"hex" if "0x" in s.lower() else "dec"]+=1
        if row!=ref:
            fields=tuple(name for name,a,b in zip(("id","mode","call","se","mant","end","errno","flags","pad"),row,ref) if a!=b)
            tag=(m,"hex" if "0x" in s.lower() else "dec",fields)
            diffs[tag]+=1
            examples.setdefault(tag,(s[:160],row[3:],ref[3:]))
print("records",len(mp["ref"]),"rational checks",oracle,"rational failed groups",indep)
print("musl vs rational values",sum(numerical.values()),numerical)
print("exact Musl differential",sum(diffs.values()),diffs)
for tag,case in examples.items():print(tag,case)
assert not indep
if "--strict" in sys.argv:assert not diffs
