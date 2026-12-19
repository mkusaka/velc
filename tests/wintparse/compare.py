from pathlib import Path
import struct
from itertools import zip_longest
from collections import Counter
s=struct.Struct("<IiiiiiQ")
matching=0
n=0
kinds=Counter()
for a,b in zip_longest(*[s.iter_unpack(Path(f).read_bytes()) for f in ("musl.bin","velc.bin")]):
    n+=1
    if a!=b:
        if n-matching<30: print(a,b)
        kinds[tuple(i for i,(x,y) in enumerate(zip(a,b)) if x!=y)]+=1
    else:
        matching+=1
print(n,"records",n-matching,"differing",kinds)
assert n>100000 and n==matching
