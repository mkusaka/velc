"""Optional paired timings; verification checks are not timing thresholds."""
import csv, os, random, statistics, subprocess, sys
from collections import defaultdict
from pathlib import Path
p=Path(sys.argv[1]); repeats=int(sys.argv[2]); rng=random.Random(904663)
cpu=sorted(os.sched_getaffinity(0))[int(os.environ.get('BENCH_CPU_INDEX','0'))]
cases=[(8192,4,k,5,0) for k in (0,1,2,3,4,5,6,7,8)]+[(1024,32,k,20,1) for k in (0,2,3,4,6)]+[(24,4,k,1000,0) for k in (0,2,3)]
cases += [(1024,w,2,20,c) for w in (47,127,128) for c in (0,1)]
providers=['before','aa','after','musl','glibc'];timings=defaultdict(list);digests={}
with open(sys.argv[3],'x',encoding='ascii',newline='') as f:
 out=csv.writer(f,lineterminator='\n');out.writerow(['repeat','cpu','items','width','distribution','rounds','context','provider','elapsed_ns','comparisons','digest'])
 for rep in range(repeats):
  rng.shuffle(cases)
  for c in cases:
   rng.shuffle(providers)
   for prov in providers:
    ns,count,digest=subprocess.check_output(['taskset','-c',str(cpu),str(p/prov),*(str(v) for v in c)],timeout=20,text=True).split()
    assert digests.setdefault(c,digest)==digest
    timings[c,prov].append(int(ns)/c[3]);out.writerow([rep,cpu,*c,prov,ns,count,digest])
for c in sorted(cases):
 print(c,' '.join(f'{n} {statistics.median(timings[c,n])/1e3:.2f}' for n in ['before','aa','after','musl','glibc']),flush=True)
