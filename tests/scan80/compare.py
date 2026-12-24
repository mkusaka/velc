from pathlib import Path
from struct import Struct
from collections import Counter
r=Struct("<IBBBBiiiiiI16s")
a,b=[list(r.iter_unpack(Path(s+".bin").read_bytes())) for s in ("ref","cand")]
assert len(a)==len(b)>10000
counts=Counter()
demo={}
for x,y in zip(a,b):
    assert x[:5]==y[:5]
    if x==y:continue
    tag=(x[3],x[4]%2,tuple(i for i,(k,l) in enumerate(zip(x,y)) if k!=l))
    counts[tag]+=1
    demo.setdefault(tag,(x,y))
print(len(a),"compared",sum(counts.values()),"differing",counts)
for tag,p in demo.items():print(tag,p)
assert not counts
