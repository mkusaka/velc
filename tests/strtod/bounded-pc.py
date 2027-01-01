"""Compare all precision strata with raw musl records."""
from itertools import zip_longest
import sys

with open(sys.argv[1]) as pinned, open(sys.argv[2]) as native, open(sys.argv[3]) as owned, open(sys.argv[4]) as pinned_pie:
    before = open(sys.argv[5]) if len(sys.argv) > 5 else None
    normal = reduced = changed = 0
    for r, n, o, p in zip_longest(pinned, native, owned, pinned_pie):
        assert None not in (r,n,o,p) and n == o and r == p, (r,n,o,p)
        old = before.readline() if before else None
        if r.startswith("rows="):
            assert n == r == f"rows={normal + reduced}\n" and normal + reduced == 9216
            assert all(not s.read() for s in (pinned, native, owned, pinned_pie))
            assert not before or (old == r and not before.read())
            break
        a=r.rstrip().split(":")
        assert len(a) == 11 and n == r, (r,n)
        pc,cat = int(a[1]),int(a[3])
        if cat < 4 or pc == 3 or a[-1] in ("1e241", "-1e241", "1e-241", "-1e-241"):
            normal += 1
        else:
            reduced += 1
        if before:
            assert old.rstrip().split(":")[:6] == a[:6]
            changed += old != r
    else:
        raise RuntimeError("Missing row-count seal")
    if before:
        before.close()
print(f"{normal} normal or PC64 and {reduced} reduced-PC records match raw musl; {changed} from prior policy")
