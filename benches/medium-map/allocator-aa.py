import os,random,statistics as s,subprocess as p,sys,json
from pathlib import Path
root=Path(sys.argv[1]).resolve()
assert (root/"old").read_bytes()==(root/"aa").read_bytes()
os.sched_setaffinity(0,{int(sys.argv[2])})
rng=random.Random(1300)
names=['old','aa','new','musl','glibc']
for size in [16,64,4376,16384,65536]:
    sets={x:[] for x in names}; digest=set()
    for i in range(7):
        order=names.copy();rng.shuffle(order)
        for x in order:
            t,check,a,b=map(int,p.check_output([str(root/x),str(size)],timeout=12).split())
            sets[x].append((t/(512*24),a,b));digest.add(check)
            print(json.dumps(dict(size=size,round=i,profile=x,ns=t,digest=check,rss_live=a,rss_after=b)),file=sys.stderr,flush=True)
    assert len(digest)==1,digest
    print(size, {x:tuple(round(s.median(v),1) for v in zip(*sets[x])) for x in names},
         {x:round(s.median(100*(a[0]/b[0]-1) for a,b in zip(sets[x],sets['old'])),1) for x in ('aa','new')},flush=True)
