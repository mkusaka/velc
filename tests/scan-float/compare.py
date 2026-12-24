from struct import Struct
from pathlib import Path
from collections import Counter
rec=Struct("<8iQ")
a,b=[list(rec.iter_unpack(Path(x+".bin").read_bytes())) for x in ["musl","velc"]]
assert len(a)==len(b)>0
diffs=[(x,y) for x,y in zip(a,b) if x!=y]
print("compared",len(a),"differing",len(diffs))
print(Counter((x[0],x[3],tuple(i for i,(a,b) in enumerate(zip(x,y)) if a!=b)) for x,y in diffs))
for x,y in diffs[:40]:
    print(x,y)
assert not diffs
