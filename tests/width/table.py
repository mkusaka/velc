"""Encode only measured compatibility intervals, not reference implementation."""
from pathlib import Path
import itertools,sys
limit=0x20000
path=Path(sys.argv[2])
data=Path(sys.argv[1]).read_bytes()
assert len(data) == 0x110000 and all(v<=3 for v in data)
x=0; values=[]
for v,g in itertools.groupby(data[:limit]):
    values.append(x*4+v)
    x+=sum(1 for _ in g)
values.append(limit*4+2)
assert x==limit and values[0]==1 and values[-1]==limit*4+2
assert all(a//4<b//4 for a,b in zip(values,values[1:]))
for i,(a,b) in enumerate(zip(values,values[1:])):
    assert data[a//4:b//4]==bytes([a%4])*(b//4-a//4)
s='''// Generated from wcwidth observations over release-pinned musl v1.2.6.
 // Each word encodes an interval start and its measured width plus one.
 // See tests/width/README.md for provenance and regeneration.
 use vstd::prelude::*;
 verus! {
 pub const CELLS: [u32; %d] = [\n'''%len(values)
s+=''.join('    '+''.join(f'0x{v:06x}, ' for v in values[i:i+8]).rstrip()+'\n' for i in range(0,len(values),8))
s+='];\n}\n'
path.write_text(s.replace('\n ','\n'))
