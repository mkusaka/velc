import struct
import sys
from pathlib import Path
u64=struct.Struct("<Q")
wide=struct.Struct("<IBBHQiiii")
if sys.argv[1]=="extract":
    c=tuple(x[0] for x in u64.iter_unpack(Path(sys.argv[2]).read_bytes()))
    i=0
    words=[]
    while i<len(c):
        j=c.index(0,i)
        s=bytes(c[i:j])
        assert b"\n" not in s
        words.append(s)
        i=j+33
    assert i==len(c)
    Path(sys.argv[3]).write_bytes(b"\n".join(words)+b"\n")
else:
    rows=Path(sys.argv[2]).read_bytes().split(b"\n")[:-1]
    dx=list(wide.iter_unpack(Path(sys.argv[3]).read_bytes()))
    fx=list(wide.iter_unpack(Path(sys.argv[4]).read_bytes()))
    for arm,path in enumerate(sys.argv[5:]):
        with open(path,"wb") as f:
            assert len(dx)==len(fx)==len(rows)*8
            for i,s in enumerate(rows):
                for b in s+b"\0":
                    f.write(u64.pack(b))
                for mode in range(4):
                    for records in (dx,fx):
                        r=records[i*8+mode*2+arm]
                        assert r[:4]==(i,mode,arm,0)
                        for v in r[4:8]:
                            f.write(u64.pack(v))
