import os,random,statistics,subprocess,sys
from pathlib import Path

directory=Path(sys.argv[1]).resolve()
cpu=min(os.sched_getaffinity(0)); os.sched_setaffinity(0,{cpu})
gen=random.Random(983712)
modes=['musl','glibc','old','aa','new','owned']
for n,k in [(1024,4096),(4096,2048),(65536,448)]:
    rows={x:[] for x in modes}
    expected=set()
    for i in range(13):
        order=modes.copy();gen.shuffle(order)
        for x in order:
            q=subprocess.check_output([directory / x,str(n),str(k)],text=True,timeout=12).split()
            assert int(q[0])==n
            expected.add(q[2]); rows[x].append(int(q[1])/k)
    assert len(expected)==1,expected
    for mode in modes:
        print(cpu,n,mode,round(statistics.median(rows[mode]),2),
              round(min(rows[mode]),2),round(max(rows[mode]),2),next(iter(expected)))
    for mode in ['new','aa']:
        d=[(x-y)/y*100 for x,y in zip(rows[mode],rows['old'])]
        print('paired',n,mode,round(statistics.median(d),1),round(min(d),1),round(max(d),1))
