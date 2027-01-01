"""Compare the still-signaled hardware exception banks as well as public fenv."""
from itertools import zip_longest
import sys
import gzip

with gzip.open(sys.argv[1],"rt") as ref, gzip.open(sys.argv[2],"rt") as crt, gzip.open(sys.argv[3],"rt") as owned, gzip.open(sys.argv[4],"rt") as pinned:
    before=gzip.open(sys.argv[5],"rt") if len(sys.argv)==6 else None
    selected=other=old_delta=old_bits=old_flags=old_errno=0
    for r,c,o,p in zip_longest(ref,crt,owned,pinned):
        assert None not in (r,c,o,p) and c==o and p==r, (r,c,o,p)
        prior=before.readline() if before else None
        if r.startswith('rows='):
            assert r==c==f'rows={selected+other}\n'
            assert selected==3200 and other==7552
            assert all(not f.read() for f in (ref,crt,owned,pinned))
            assert not before or (r==prior and not before.read())
            break
        x,y=r.rstrip().split(':'),c.rstrip().split(':')
        assert len(x)==len(y)==13 and r==c, (r,c)
        pc,cat,case=int(x[1]),int(x[3]),int(x[4])
        if pc!=3 and cat<50 and case<56:
            selected+=1
        else:
            other+=1
        if before:
            z=prior.rstrip().split(':')
            assert len(z)==13 and z[:8]==x[:8]
            old_delta+=r!=prior
            old_bits+=x[12]!=z[12]
            old_flags+=x[9]!=z[9]
            old_errno+=x[8]!=z[8]
    else:
        raise RuntimeError('Missing row-count seal')
    if before:
        before.close()
print(f'{selected} x87 deeper-subnormal and {other} other records match raw musl'
      +(f'; {old_delta} move from prior policy ({old_bits} bits, {old_flags} public flags, {old_errno} errno)' if before else ''))
