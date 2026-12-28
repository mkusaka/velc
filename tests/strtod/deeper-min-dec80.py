"""Compare the still-signaled hardware exception banks as well as public fenv."""
from itertools import zip_longest
import sys
import gzip
from underflow_errno import expected

with gzip.open(sys.argv[1],"rt") as ref, gzip.open(sys.argv[2],"rt") as crt, gzip.open(sys.argv[3],"rt") as owned, gzip.open(sys.argv[4],"rt") as pinned:
    before=gzip.open(sys.argv[5],"rt") if len(sys.argv)==6 else None
    selected=excluded=known=old_delta=old_bits=old_flags=old_errno=0
    for r,c,o,p in zip_longest(ref,crt,owned,pinned):
        assert None not in (r,c,o,p) and c==o and p==r, (r,c,o,p)
        prior=before.readline() if before else None
        if r.startswith('rows='):
            assert r==c==f'rows={selected+excluded}\n'
            assert selected==1280 and excluded==9472
            assert all(not f.read() for f in (ref,crt,owned,pinned))
            assert not before or (r==prior and not before.read())
            break
        x,y=r.rstrip().split(':'),c.rstrip().split(':')
        assert len(x)==len(y)==13 and x[:8]==y[:8]
        pc,cat,case=int(x[1]),int(x[3]),int(x[4])
        if pc!=3 and cat<=4 and case<56:
            selected+=1
            assert expected(r)==c, (r,c)
            # This diagnostic remains subnormal; keep actual inexact
            # and errno, without inferring an underflow flag from bits.
            if pc==0 and cat==0 and x[2]=='2' and x[6]=='0':
                assert int(y[9],16)&0x20 and y[8]=='34' and y[12][-4:]=='0000', (r,c)
            if before:
                z=prior.rstrip().split(':')
                assert len(z)==13 and z[:8]==x[:8]
                old_delta+=r!=prior
                old_bits+=x[12]!=z[12]
                old_flags+=x[9]!=z[9]
                old_errno+=x[8]!=z[8]
        else:
            excluded+=1
            known+=c!=r
            assert not before or prior==c, (prior,c)
    else:
        raise RuntimeError('Missing row-count seal')
    if before:
        assert old_delta>0
        before.close()
print(f'{selected} x87 deeper-subnormal rows exact; {excluded} excluded ({known} differ vs pin); {old_delta} prior mismatches fixed ({old_bits} bits, {old_flags} public flags, {old_errno} errno)' if before else
      f'{selected} x87 deeper-subnormal rows exact; {excluded} excluded ({known} differ vs pin)')
