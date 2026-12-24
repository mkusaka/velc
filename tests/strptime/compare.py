from pathlib import Path
from struct import Struct
from collections import Counter
from itertools import zip_longest
r=Struct("<I12iIqII")
a,b=[list(r.iter_unpack(Path(x+".bin").read_bytes())) for x in ("musl","velc")]
assert len(a)==len(b)>100000
counts=Counter();examples={}
for x,y in zip(a,b):
    if x==y:continue
    tag=tuple(i for i,(u,v) in enumerate(zip(x,y)) if u!=v);counts[tag]+=1
    examples.setdefault(tag,(x,y))
print(len(a),"compared",sum(counts.values()),"differences",counts)
for tag,example in examples.items():print(tag,example)
assert not counts
