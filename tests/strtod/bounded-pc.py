"""Strict for admitted normal strata; optional baseline lock for excluded rows."""
from itertools import zip_longest
import sys
from underflow_errno import expected

with open(sys.argv[1]) as pinned, open(sys.argv[2]) as native, open(sys.argv[3]) as owned, open(sys.argv[4]) as pinned_pie:
    before = open(sys.argv[5]) if len(sys.argv) > 5 else None
    normal = excluded = known = 0
    for r, n, o, p in zip_longest(pinned, native, owned, pinned_pie):
        assert None not in (r,n,o,p) and n == o and r == p, (r,n,o,p)
        old = before.readline() if before else None
        if r.startswith("rows="):
            assert n == r == f"rows={normal + excluded}\n" and normal + excluded == 9216
            assert all(not s.read() for s in (pinned, native, owned, pinned_pie))
            assert not before or (old == r and not before.read())
            break
        a,b=r.rstrip().split(":"),n.rstrip().split(":")
        assert len(a) == len(b) == 11 and a[:6] == b[:6] and a[-1] == b[-1]
        pc,cat = int(a[1]),int(a[3])
        if cat < 4 or pc == 3 or a[-1] in ("1e241", "-1e241", "1e-241", "-1e-241"):
            assert n == expected(r, 5, 7, 8, 9), (r,n)
            normal += 1
        else:
            excluded += 1
            known += n != r
            assert not before or n == old, (n,old)
    else:
        raise RuntimeError("Missing row-count seal")
    if before:
        before.close()
print(f"{normal} exact normal or PC64 comparisons; {excluded} excluded reduced-PC rows ({known} known pinned differences)")
